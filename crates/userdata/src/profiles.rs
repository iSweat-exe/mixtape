//! The profiles of this device: who can listen ("Who is listening today?").
//!
//! Each profile has its own settings, likes, history, resume point, picture, streaming
//! service sessions and sharing identity. The list lives in `profiles.json` at the root of
//! the settings folder; a profile's files live in `profiles/<id>/` (see
//! `mixtape_core::layout`), except for the default profile, which keeps the folders the app
//! used before profiles existed.

use std::path::PathBuf;

use mixtape_core::layout::{self, DEFAULT_PROFILE};
use serde::{Deserialize, Serialize};

/// Longest name a profile can have, in characters.
pub const NAME_MAX: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Folder name (letters, digits, `-` and `_`); [`DEFAULT_PROFILE`] for the first one.
    pub id: String,
    /// Chosen name; `None` for a profile that was never named (the interface then shows a
    /// localized default).
    #[serde(default)]
    pub name: Option<String>,
    /// Identifies the profile across devices: it names its backup in a synced folder, and
    /// an imported profile keeps the one of the file it comes from.
    #[serde(default)]
    pub sync_id: String,
}

impl Profile {
    /// The name to show: the chosen one, otherwise `fallback`.
    pub fn display_name<'a>(
        &'a self,
        fallback: &'a str,
    ) -> &'a str {
        self.name.as_deref().filter(|n| !n.is_empty()).unwrap_or(fallback)
    }

    /// The profile's picture, if one was chosen.
    pub fn avatar(&self) -> Option<PathBuf> {
        layout::config_dir_of(&self.id)
            .map(|d| d.join(layout::names::AVATAR))
            .filter(|p| p.is_file())
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    profiles: Vec<Profile>,
    /// Profile used last, preselected in the picker.
    last: Option<String>,
    /// The default profile was deleted: it is not put back at the next launch.
    default_removed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The name is empty after trimming.
    EmptyName,
    /// No profile has this identifier.
    Unknown,
    /// The last remaining profile cannot be deleted: there must be someone to listen.
    Last,
    /// The list could not be written.
    Save(String),
}

impl std::fmt::Display for Error {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        match self {
            Self::EmptyName => f.write_str("the name is empty"),
            Self::Unknown => f.write_str("unknown profile"),
            Self::Last => f.write_str("the last profile cannot be deleted"),
            Self::Save(e) => write!(f, "could not save the profiles: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// The list of profiles, saved on every change.
#[derive(Debug)]
pub struct Profiles {
    path: Option<PathBuf>,
    stored: Stored,
}

/// A fresh identifier from the clock and a counter: unique enough on one device, and checked
/// against the existing ones by the caller.
fn fresh(
    prefix: &str,
    salt: u64,
) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = (nanos ^ salt.rotate_left(17) ^ (u64::from(std::process::id()) << 32))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(n.wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    format!("{prefix}{mixed:016x}")
}

/// A name cleaned for display: trimmed, spaces collapsed, cut to [`NAME_MAX`] characters.
pub fn clean_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(NAME_MAX)
        .collect()
}

/// Name of the person using this computer (the account name of the system), if known: the
/// name shown for a profile that was never named.
pub fn system_user_name() -> Option<String> {
    ["USERNAME", "USER", "LOGNAME"]
        .iter()
        .find_map(|key| std::env::var(key).ok())
        .map(|name| clean_name(&name))
        .filter(|name| !name.is_empty())
}

/// Deletes the files of a profile. The default profile lives in the root folders, which
/// also hold what every profile shares (themes, the list of profiles, other profiles): only
/// its own files go.
fn erase_files(id: &str) {
    if id != DEFAULT_PROFILE {
        for dir in [layout::config_dir_of(id), layout::data_dir_of(id)].into_iter().flatten() {
            let _ = std::fs::remove_dir_all(dir);
        }
        return;
    }
    use layout::names;
    let files = [
        (layout::config_dir_of(id), [names::SETTINGS, names::LIKED, names::AVATAR]),
        (layout::data_dir_of(id), [names::RESUME, names::HISTORY, names::IMPORT]),
    ];
    for (dir, files) in files {
        if let Some(dir) = dir {
            for file in files {
                let _ = std::fs::remove_file(dir.join(file));
            }
        }
    }
    if let Some(dir) = layout::data_dir_of(id) {
        let _ = std::fs::remove_dir_all(dir.join(names::PLAYLISTS));
    }
}

impl Profiles {
    /// The profiles saved on this device. There is always at least one; the default profile
    /// comes first unless it was deleted.
    pub fn load() -> Self {
        Self::load_from(layout::profiles_file())
    }

    pub(crate) fn load_from(path: Option<PathBuf>) -> Self {
        let mut stored: Stored = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        stored.profiles.retain(|p| layout::is_valid_profile_id(&p.id));
        let mut seen = std::collections::HashSet::new();
        stored.profiles.retain(|p| seen.insert(p.id.clone()));
        // Never empty: if the list is lost, the default profile comes back.
        if stored.profiles.is_empty()
            || (!stored.default_removed && !stored.profiles.iter().any(|p| p.id == DEFAULT_PROFILE))
        {
            stored.default_removed = false;
            stored.profiles.insert(
                0,
                Profile {
                    id: DEFAULT_PROFILE.to_owned(),
                    name: None,
                    sync_id: String::new(),
                },
            );
        }
        let mut changed = false;
        for p in &mut stored.profiles {
            if p.sync_id.is_empty() {
                p.sync_id = fresh("s", 1);
                changed = true;
            }
        }
        let profiles = Self { path, stored };
        // The synchronization identifier must not change from one launch to the next.
        if changed && let Err(e) = profiles.save() {
            tracing::warn!("{e}");
        }
        profiles
    }

    pub fn list(&self) -> &[Profile] {
        &self.stored.profiles
    }

    pub fn get(
        &self,
        id: &str,
    ) -> Option<&Profile> {
        self.stored.profiles.iter().find(|p| p.id == id)
    }

    /// The picker is shown when several people share the device.
    pub fn needs_picker(&self) -> bool {
        self.stored.profiles.len() >= 2
    }

    /// Profile used last, if it still exists.
    pub fn last(&self) -> Option<&Profile> {
        self.stored.last.as_deref().and_then(|id| self.get(id))
    }

    fn save(&self) -> Result<(), Error> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::Save(e.to_string()))?;
        }
        let bytes =
            serde_json::to_vec_pretty(&self.stored).map_err(|e| Error::Save(e.to_string()))?;
        mixtape_core::atomic_write(path, &bytes).map_err(|e| Error::Save(e.to_string()))
    }

    /// Creates a profile with its own empty folders. `sync_id` is kept when the profile
    /// comes from an imported file.
    pub fn add(
        &mut self,
        name: &str,
        sync_id: Option<&str>,
    ) -> Result<Profile, Error> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let mut id = fresh("p", 2);
        while self.get(&id).is_some() {
            id = fresh("p", 3);
        }
        let sync_id = sync_id
            .filter(|s| layout::is_valid_profile_id(s))
            .map_or_else(|| fresh("s", 4), str::to_owned);
        let profile = Profile { id, name: Some(name), sync_id };
        self.stored.profiles.push(profile.clone());
        self.save()?;
        Ok(profile)
    }

    /// Gives a profile that has never been used the identity of an imported one.
    pub fn adopt(
        &mut self,
        id: &str,
        name: &str,
        sync_id: Option<&str>,
    ) -> Result<(), Error> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let profile = self.stored.profiles.iter_mut().find(|p| p.id == id).ok_or(Error::Unknown)?;
        profile.name = Some(name);
        if let Some(sync_id) = sync_id.filter(|s| layout::is_valid_profile_id(s)) {
            profile.sync_id = sync_id.to_owned();
        }
        self.save()
    }

    /// The name given to a profile. `None` if it was never named: the name of the system
    /// account, shown in its place on this device, is not for others to see.
    pub fn chosen_name(
        &self,
        id: &str,
    ) -> Option<String> {
        let profile = self.stored.profiles.iter().find(|p| p.id == id)?;
        profile.name.clone().filter(|name| !name.is_empty())
    }

    pub fn rename(
        &mut self,
        id: &str,
        name: &str,
    ) -> Result<(), Error> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let profile = self.stored.profiles.iter_mut().find(|p| p.id == id).ok_or(Error::Unknown)?;
        profile.name = Some(name);
        self.save()
    }

    /// Deletes a profile and its files on this device. Its sessions in the system vault
    /// are not listed by the vault, so they stay until the user removes them there.
    /// The last profile is kept.
    pub fn remove(
        &mut self,
        id: &str,
    ) -> Result<(), Error> {
        let index = self.stored.profiles.iter().position(|p| p.id == id).ok_or(Error::Unknown)?;
        if self.stored.profiles.len() <= 1 {
            return Err(Error::Last);
        }
        self.stored.profiles.remove(index);
        if id == DEFAULT_PROFILE {
            self.stored.default_removed = true;
        }
        if self.stored.last.as_deref() == Some(id) {
            self.stored.last = None;
        }
        self.save()?;
        erase_files(id);
        Ok(())
    }

    /// Remembers the profile that was chosen.
    pub fn set_last(
        &mut self,
        id: &str,
    ) {
        if self.get(id).is_some() && self.stored.last.as_deref() != Some(id) {
            self.stored.last = Some(id.to_owned());
            if let Err(e) = self.save() {
                tracing::warn!("{e}");
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn file(dir: &tempfile::TempDir) -> Option<PathBuf> {
        Some(dir.path().join("profiles.json"))
    }

    #[test]
    fn the_default_profile_is_always_there() {
        let dir = tempfile::tempdir().unwrap();
        let profiles = Profiles::load_from(file(&dir));
        assert_eq!(profiles.list().len(), 1);
        assert_eq!(profiles.list()[0].id, DEFAULT_PROFILE);
        assert!(!profiles.needs_picker(), "a single profile starts directly");
        assert_eq!(profiles.list()[0].display_name("Me"), "Me");
        assert!(!profiles.list()[0].sync_id.is_empty());
    }

    #[test]
    fn only_a_chosen_name_is_given_to_others() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::load_from(file(&dir));
        assert_eq!(profiles.chosen_name(DEFAULT_PROFILE), None);
        profiles.rename(DEFAULT_PROFILE, " Ana ").unwrap();
        assert_eq!(profiles.chosen_name(DEFAULT_PROFILE).as_deref(), Some("Ana"));
        assert_eq!(profiles.chosen_name("unknown"), None);
    }

    #[test]
    fn profiles_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::load_from(file(&dir));
        let kid = profiles.add("  Lea   the  kid ", None).unwrap();
        assert_eq!(kid.name.as_deref(), Some("Lea the kid"));
        assert!(layout::is_valid_profile_id(&kid.id));
        profiles.set_last(&kid.id);
        assert!(profiles.needs_picker());

        let again = Profiles::load_from(file(&dir));
        assert_eq!(again.list().len(), 2);
        assert_eq!(again.get(&kid.id), Some(&kid));
        assert_eq!(again.last().map(|p| p.id.as_str()), Some(kid.id.as_str()));
    }

    #[test]
    fn names_are_cleaned_and_required() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::load_from(file(&dir));
        assert_eq!(profiles.add("   ", None), Err(Error::EmptyName));
        let long = profiles.add(&"a".repeat(80), None).unwrap();
        assert_eq!(long.name.unwrap().chars().count(), NAME_MAX);
        assert_eq!(profiles.rename("nope", "x"), Err(Error::Unknown));
        profiles.rename(DEFAULT_PROFILE, "Main").unwrap();
        assert_eq!(profiles.get(DEFAULT_PROFILE).unwrap().name.as_deref(), Some("Main"));
    }

    #[test]
    fn identifiers_are_unique_and_the_default_profile_stays() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::load_from(file(&dir));
        let a = profiles.add("A", None).unwrap();
        let b = profiles.add("B", None).unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(a.sync_id, b.sync_id);
        assert_eq!(profiles.remove("unknown"), Err(Error::Unknown));
        profiles.remove(&a.id).unwrap();
        assert!(profiles.get(&a.id).is_none());
        assert_eq!(profiles.list().len(), 2);
    }

    #[test]
    fn the_default_profile_can_be_deleted_but_not_the_last_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::load_from(file(&dir));
        assert_eq!(profiles.remove(DEFAULT_PROFILE), Err(Error::Last));
        let b = profiles.add("B", None).unwrap();
        profiles.remove(DEFAULT_PROFILE).unwrap();
        assert_eq!(profiles.remove(&b.id), Err(Error::Last));

        // It does not come back at the next launch.
        let again = Profiles::load_from(file(&dir));
        let ids: Vec<_> = again.list().iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [b.id.as_str()]);
    }

    #[test]
    fn an_imported_profile_keeps_its_sync_id() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::load_from(file(&dir));
        let p = profiles.add("Imported", Some("s0123abcd")).unwrap();
        assert_eq!(p.sync_id, "s0123abcd");
        // A sync identifier that could escape a file name is replaced.
        let q = profiles.add("Evil", Some("../../x")).unwrap();
        assert!(layout::is_valid_profile_id(&q.sync_id));
    }

    #[test]
    fn a_damaged_list_is_replaced_by_the_default_one() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("profiles.json"), b"{ not json").unwrap();
        let profiles = Profiles::load_from(file(&dir));
        assert_eq!(profiles.list().len(), 1);
        // Identifiers read from disk are checked: they become folder names.
        std::fs::write(
            dir.path().join("profiles.json"),
            br#"{ "profiles": [ { "id": "../evil" }, { "id": "ok" }, { "id": "ok" } ] }"#,
        )
        .unwrap();
        let profiles = Profiles::load_from(file(&dir));
        let ids: Vec<_> = profiles.list().iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [DEFAULT_PROFILE, "ok"]);
    }
}
