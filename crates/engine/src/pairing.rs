//! Pairing a phone with a computer: what the computer sends and how the phone takes it in.
//!
//! The bundle holds the profile (settings, likes, history, photo), the person's sharing key,
//! which makes both devices the same person, the shared playlists, and where to reach the
//! computer: from then on both keep their profile alike (see `mixtape_p2p`, own devices). Streaming accounts
//! and keys are not in it: each device signs in on its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mixtape_core::layout;
pub use mixtape_p2p::pairing::{Offer, OfferStatus, receive};
use mixtape_share::Store;
use mixtape_share::keys::{Identity, KeyStore, OsKeyStore};
use mixtape_userdata::backup::{Archive, Dirs};
use mixtape_userdata::profiles::Profiles;
use serde::{Deserialize, Serialize};

const VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
struct Bundle {
    v: u8,
    /// The profile, as a backup file.
    profile: String,
    /// The secret half of the sharing key.
    user: [u8; 32],
    /// The files of the shared playlists, by name.
    playlists: BTreeMap<String, String>,
    /// Where to reach the computer from now on (see `Node::address_card`).
    #[serde(default)]
    device: Option<String>,
}

/// Where the active profile keeps what a bundle carries.
#[derive(Debug, Clone)]
pub struct Places {
    pub dirs: Dirs,
    pub playlists: PathBuf,
}

impl Places {
    pub fn active() -> Result<Self, String> {
        let missing = || "profile folder not found".to_owned();
        Ok(Self {
            dirs: Dirs::of(&layout::active_profile()).ok_or_else(missing)?,
            playlists: layout::playlists_dir().ok_or_else(missing)?,
        })
    }
}

/// A file of the playlists folder: nothing that could write elsewhere.
fn is_playlist_file(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|stem| {
        !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
    })
}

fn playlist_files(dir: &Path) -> BTreeMap<String, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !is_playlist_file(&name) {
                return None;
            }
            Some((name, std::fs::read_to_string(entry.path()).ok()?))
        })
        .collect()
}

fn pack(
    places: &Places,
    keys: &dyn KeyStore,
    name: &str,
    sync_id: &str,
    device: Option<String>,
) -> Result<Vec<u8>, String> {
    let identity = Identity::load_or_create(keys).map_err(|e| e.to_string())?;
    let archive = Archive::capture(&places.dirs, name, sync_id);
    let bundle = Bundle {
        v: VERSION,
        profile: String::from_utf8(archive.to_bytes()).map_err(|e| e.to_string())?,
        user: identity.user_secret().to_bytes(),
        playlists: playlist_files(&places.playlists),
        device,
    };
    serde_json::to_vec(&bundle).map_err(|e| e.to_string())
}

/// Takes a bundle in; returns the name the profile has on the computer.
fn unpack(
    places: &Places,
    keys: &dyn KeyStore,
    bytes: &[u8],
) -> Result<(String, String), String> {
    let invalid = || "what the computer sent cannot be read".to_owned();
    let bundle: Bundle = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if bundle.v != VERSION {
        return Err("update Mixtape on both devices".into());
    }
    let archive = Archive::from_bytes(bundle.profile.as_bytes()).map_err(|e| e.to_string())?;
    if !bundle.playlists.keys().all(|name| is_playlist_file(name)) {
        return Err(invalid());
    }
    // Everything is checked: from here on, this device changes.
    archive.merge(&places.dirs).map_err(|e| e.to_string())?;
    Identity::adopt_user_key(keys, &bundle.user).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&places.playlists).map_err(|e| e.to_string())?;
    for (name, text) in &bundle.playlists {
        let path = places.playlists.join(name);
        // A copy already here catches up over the network.
        if !path.exists() {
            mixtape_core::atomic_write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    if let Some(card) = &bundle.device
        && let Ok(store) = Store::open(&places.playlists)
    {
        // Without it, the computer is still found through the shared playlists.
        let _ = store.add_own_device(card);
    }
    Ok((archive.name, archive.sync_id))
}

/// Everything to hand to a phone, from the active profile; `device` is the address card of
/// this computer. Blocking.
pub fn pairing_bundle(device: Option<String>) -> Result<Vec<u8>, String> {
    let profiles = Profiles::load();
    let profile = profiles.get(&layout::active_profile()).ok_or("unknown profile")?;
    pack(
        &Places::active()?,
        &OsKeyStore,
        profile.name.as_deref().unwrap_or_default(),
        &profile.sync_id,
        device,
    )
}

/// Takes what the computer sent into the active profile. The files of the profile are
/// rewritten, so nothing must save them meanwhile (see [`crate::Desk::pair`]).
pub fn apply_pairing(bytes: &[u8]) -> Result<(), String> {
    let (name, sync_id) = unpack(&Places::active()?, &OsKeyStore, bytes)?;
    let mut profiles = Profiles::load();
    let id = layout::active_profile();
    let unnamed = profiles.get(&id).is_some_and(|p| p.name.is_none());
    if unnamed && !name.is_empty() {
        let sync_id = (!sync_id.is_empty()).then_some(sync_id.as_str());
        profiles.adopt(&id, &name, sync_id).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use mixtape_core::layout::names;
    use mixtape_share::keys::MemoryKeyStore;

    use super::*;

    fn places(
        root: &tempfile::TempDir,
        who: &str,
    ) -> Places {
        let base = root.path().join(who);
        let places = Places {
            dirs: Dirs { config: base.join("config"), data: base.join("data") },
            playlists: base.join("data").join("playlists"),
        };
        std::fs::create_dir_all(&places.dirs.config).unwrap();
        std::fs::create_dir_all(&places.playlists).unwrap();
        places
    }

    #[test]
    fn the_phone_becomes_the_same_person() {
        let root = tempfile::tempdir().unwrap();
        let (computer, phone) = (places(&root, "computer"), places(&root, "phone"));
        std::fs::write(computer.dirs.config.join(names::LIKED), b"[]").unwrap();
        std::fs::write(computer.playlists.join("abc.json"), "{}").unwrap();
        std::fs::write(computer.playlists.join("abc.json.corrupt"), "no").unwrap();
        let (mine, theirs) = (MemoryKeyStore::default(), MemoryKeyStore::default());
        let before = Identity::load_or_create(&theirs).unwrap();

        let bytes = pack(&computer, &mine, "Sam", "", None).unwrap();
        let (name, _) = unpack(&phone, &theirs, &bytes).unwrap();

        let computer_is = Identity::load_or_create(&mine).unwrap();
        let phone_is = Identity::load_or_create(&theirs).unwrap();
        assert_eq!(name, "Sam");
        assert_eq!(phone_is.user(), computer_is.user());
        assert_eq!(phone_is.device(), before.device());
        assert!(phone.dirs.config.join(names::LIKED).is_file());
        assert!(phone.playlists.join("abc.json").is_file());
        assert!(!phone.playlists.join("abc.json.corrupt").exists());
    }

    #[test]
    fn a_bundle_cannot_write_outside_the_playlists() {
        let root = tempfile::tempdir().unwrap();
        let (computer, phone) = (places(&root, "computer"), places(&root, "phone"));
        let keys = MemoryKeyStore::default();
        let before = Identity::load_or_create(&keys).unwrap();
        let mut bundle: Bundle = serde_json::from_slice(
            &pack(&computer, &MemoryKeyStore::default(), "", "", None).unwrap(),
        )
        .unwrap();
        bundle.playlists.insert("../evil.json".into(), "{}".into());
        let bytes = serde_json::to_vec(&bundle).unwrap();
        assert!(unpack(&phone, &keys, &bytes).is_err());
        assert_eq!(Identity::load_or_create(&keys).unwrap().user(), before.user());
    }
}
