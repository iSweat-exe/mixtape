//! Profile backup: the file people export and import, and what is written to a synchronized
//! cloud folder (see [`crate::cloud`]).
//!
//! A backup holds the data of one profile that belongs to the person: settings, likes,
//! listening history, resume point and picture. It never holds credentials: streaming
//! service sessions, the SoundCloud and Last.fm keys and the sharing identity stay in the
//! system vault of the device, so a backup file can be shared or stored in a cloud drive
//! without handing out anyone's accounts. Shared playlists are tied to the sharing identity
//! and are not part of it either.
//!
//! The file is one JSON document; the picture, the only binary file, travels as base64.
//! Reading is all or nothing: every file is checked before anything is written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use data_encoding::BASE64;
use mixtape_core::layout::{self, names};
use serde::{Deserialize, Serialize};

use crate::profiles::{Profile, Profiles, clean_name};
use crate::settings::{BackgroundChoice, Settings, SoundCloudMode};

/// Extension of backup files.
pub const EXTENSION: &str = "mixtape-profile";

const FORMAT: &str = "mixtape-profile";
const VERSION: u32 = 1;
/// Largest file accepted in a backup, and largest backup (a damaged or hostile file must not
/// fill the disk or the memory).
const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
const MAX_BACKUP_BYTES: u64 = 48 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Config,
    Data,
}

/// The files of a profile that a backup carries. The key is both the name in the backup and
/// the name on disk.
const ITEMS: [(&str, Place); 5] = [
    (names::SETTINGS, Place::Config),
    (names::LIKED, Place::Config),
    (names::AVATAR, Place::Config),
    (names::RESUME, Place::Data),
    (names::HISTORY, Place::Data),
];

/// Where a profile keeps its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Dirs {
    pub fn of(profile: &str) -> Option<Self> {
        Some(Self {
            config: layout::config_dir_of(profile)?,
            data: layout::data_dir_of(profile)?,
        })
    }

    fn dir(
        &self,
        place: Place,
    ) -> &Path {
        match place {
            Place::Config => &self.config,
            Place::Data => &self.data,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Not a Mixtape backup (or damaged).
    Invalid(String),
    /// Written by a newer version of the app.
    TooNew(u32),
    TooLarge,
    Io(String),
    Profiles(crate::profiles::Error),
}

impl std::fmt::Display for Error {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        match self {
            Self::Invalid(e) => write!(f, "not a valid profile file: {e}"),
            Self::TooNew(v) => write!(f, "profile file version {v} is newer than this app"),
            Self::TooLarge => f.write_str("the profile file is too large"),
            Self::Io(e) => f.write_str(e),
            Self::Profiles(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::profiles::Error> for Error {
    fn from(e: crate::profiles::Error) -> Self {
        Self::Profiles(e)
    }
}

fn io(e: &std::io::Error) -> Error {
    Error::Io(e.to_string())
}

/// What goes into the JSON document.
#[derive(Serialize, Deserialize)]
struct Wire {
    format: String,
    version: u32,
    name: String,
    sync_id: String,
    exported_at: u64,
    files: BTreeMap<String, String>,
}

/// A profile's data, checked and ready to be written or restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    /// Name of the profile when it was saved (empty if it had none).
    pub name: String,
    /// Identifies the profile across devices (names its file in a synchronized folder).
    pub sync_id: String,
    /// When the backup was made, in milliseconds since the Unix epoch.
    pub exported_at: u64,
    files: BTreeMap<String, Vec<u8>>,
}

/// Settings without anything that opens an account: the SoundCloud and Last.fm keys are
/// dropped (their services come back switched off). So is what only makes sense on the device
/// it was chosen on: the backup folder, and the files shown as background, which a hostile
/// backup could point at any file of the person. Applied when saving and when reading.
fn sanitize_settings(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut settings: Settings = toml::from_str(std::str::from_utf8(bytes).ok()?).ok()?;
    settings.soundcloud.client_id.clear();
    settings.soundcloud.mode = SoundCloudMode::Off;
    settings.lastfm.api_key.clear();
    settings.lastfm.username.clear();
    settings.lastfm.enabled = false;
    settings.backup = Default::default();
    settings.app.pending_installer = None;
    settings.appearance.image_path = None;
    settings.appearance.video_path = None;
    // Without its file, this background would be an empty one.
    settings.appearance.background = settings
        .appearance
        .background
        .filter(|b| !matches!(b, BackgroundChoice::Image | BackgroundChoice::Video));
    toml::to_string_pretty(&settings).ok().map(String::into_bytes)
}

/// Checks that a file is what its name says, so a backup can never write garbage over a
/// working profile.
fn check_file(
    key: &str,
    bytes: &[u8],
) -> Result<(), String> {
    match key {
        k if k == names::SETTINGS => {
            let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
            toml::from_str::<Settings>(text).map(drop).map_err(|e| e.to_string())
        }
        k if k == names::LIKED => serde_json::from_slice::<Vec<mixtape_share::Track>>(bytes)
            .map(drop)
            .map_err(|e| e.to_string()),
        k if k == names::HISTORY => serde_json::from_slice::<Vec<crate::history::Listen>>(bytes)
            .map(drop)
            .map_err(|e| e.to_string()),
        k if k == names::RESUME => serde_json::from_slice::<crate::resume::Resume>(bytes)
            .map(drop)
            .map_err(|e| e.to_string()),
        k if k == names::AVATAR => match image::guess_format(bytes) {
            Ok(image::ImageFormat::Jpeg) => Ok(()),
            _ => Err("the picture is not a JPEG image".to_owned()),
        },
        other => Err(format!("unexpected file {other}")),
    }
}

impl Archive {
    /// Reads the files of a profile (the ones that exist).
    pub fn capture(
        dirs: &Dirs,
        name: &str,
        sync_id: &str,
    ) -> Self {
        let mut files = BTreeMap::new();
        for (key, place) in ITEMS {
            let Ok(bytes) = std::fs::read(dirs.dir(place).join(key)) else {
                continue;
            };
            let bytes = if key == names::SETTINGS {
                match sanitize_settings(&bytes) {
                    Some(b) => b,
                    None => continue,
                }
            } else {
                bytes
            };
            if bytes.len() <= MAX_FILE_BYTES && check_file(key, &bytes).is_ok() {
                files.insert(key.to_owned(), bytes);
            }
        }
        Self {
            name: clean_name(name),
            sync_id: sync_id.to_owned(),
            exported_at: mixtape_core::now_ms(),
            files,
        }
    }

    /// Captures a profile of this device.
    pub fn capture_profile(profile: &Profile) -> Option<Self> {
        let dirs = Dirs::of(&profile.id)?;
        Some(Self::capture(&dirs, profile.name.as_deref().unwrap_or_default(), &profile.sync_id))
    }

    /// Names of the files it holds.
    pub fn file_names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// Whether a file is part of the backup.
    pub fn has(
        &self,
        key: &str,
    ) -> bool {
        self.files.contains_key(key)
    }

    /// Identifies the content, without the time and the resume point (which moves with every
    /// second of listening): a backup is only rewritten when something else has changed.
    pub fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut feed = |bytes: &[u8]| {
            for b in bytes {
                hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        feed(self.name.as_bytes());
        for (key, bytes) in &self.files {
            if key != names::RESUME {
                feed(key.as_bytes());
                feed(&(bytes.len() as u64).to_le_bytes());
                feed(bytes);
            }
        }
        hash
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let wire = Wire {
            format: FORMAT.to_owned(),
            version: VERSION,
            name: self.name.clone(),
            sync_id: self.sync_id.clone(),
            exported_at: self.exported_at,
            files: self.files.iter().map(|(k, v)| (k.clone(), BASE64.encode(v))).collect(),
        };
        serde_json::to_vec_pretty(&wire).unwrap_or_default()
    }

    /// Reads and checks a backup.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let wire: Wire =
            serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
        if wire.format != FORMAT {
            return Err(Error::Invalid("wrong format".into()));
        }
        if wire.version > VERSION {
            return Err(Error::TooNew(wire.version));
        }
        let mut files = BTreeMap::new();
        let mut total = 0u64;
        for (key, text) in wire.files {
            if !ITEMS.iter().any(|(k, _)| *k == key) {
                return Err(Error::Invalid(format!("unexpected file {key}")));
            }
            let decoded =
                BASE64.decode(text.as_bytes()).map_err(|e| Error::Invalid(e.to_string()))?;
            total += decoded.len() as u64;
            if decoded.len() > MAX_FILE_BYTES || total > MAX_BACKUP_BYTES {
                return Err(Error::TooLarge);
            }
            check_file(&key, &decoded).map_err(|e| Error::Invalid(format!("{key}: {e}")))?;
            // The file may not come from `capture`: nothing it says about this device counts.
            let decoded = if key == names::SETTINGS {
                sanitize_settings(&decoded)
                    .ok_or_else(|| Error::Invalid(format!("{key}: unreadable")))?
            } else {
                decoded
            };
            files.insert(key, decoded);
        }
        Ok(Self {
            name: clean_name(&wire.name),
            sync_id: if layout::is_valid_profile_id(&wire.sync_id) {
                wire.sync_id
            } else {
                String::new()
            },
            exported_at: wire.exported_at,
            files,
        })
    }

    /// Reads a backup file.
    pub fn read(path: &Path) -> Result<Self, Error> {
        let size = std::fs::metadata(path).map_err(|e| io(&e))?.len();
        if size > MAX_BACKUP_BYTES * 2 {
            return Err(Error::TooLarge);
        }
        Self::from_bytes(&std::fs::read(path).map_err(|e| io(&e))?)
    }

    /// Writes the backup file (atomically: a cloud client never sees half a file).
    pub fn write(
        &self,
        path: &Path,
    ) -> Result<(), Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| io(&e))?;
        }
        mixtape_core::atomic_write(path, &self.to_bytes()).map_err(|e| io(&e))
    }

    /// Writes the files into a profile's folders. The files the backup does not hold are
    /// left as they are.
    pub fn restore(
        &self,
        dirs: &Dirs,
    ) -> Result<(), Error> {
        for (key, place) in ITEMS {
            let Some(bytes) = self.files.get(key) else {
                continue;
            };
            let dir = dirs.dir(place);
            std::fs::create_dir_all(dir).map_err(|e| io(&e))?;
            mixtape_core::atomic_write(&dir.join(key), bytes).map_err(|e| io(&e))?;
        }
        Ok(())
    }
}

/// The likes of the other device, then those only this one has.
fn merge_likes(
    mine: &[u8],
    theirs: &[u8],
) -> Option<Vec<u8>> {
    let mut all: Vec<mixtape_share::Track> = serde_json::from_slice(theirs).ok()?;
    let mine: Vec<mixtape_share::Track> = serde_json::from_slice(mine).ok()?;
    let only_mine: Vec<_> =
        mine.into_iter().filter(|m| !all.iter().any(|t| t.0.same_track(&m.0))).collect();
    all.extend(only_mine);
    serde_json::to_vec(&all).ok()
}

/// The listens of both, oldest first, each one once.
fn merge_history(
    mine: &[u8],
    theirs: &[u8],
) -> Option<Vec<u8>> {
    use crate::history::{Listen, MAX_ENTRIES};
    let mut all: Vec<Listen> = serde_json::from_slice(mine).ok()?;
    all.extend(serde_json::from_slice::<Vec<Listen>>(theirs).ok()?);
    all.sort_by(|a, b| (a.at, &a.title, &a.artist).cmp(&(b.at, &b.title, &b.artist)));
    all.dedup_by(|a, b| a.at == b.at && a.title == b.title && a.artist == b.artist);
    let excess = all.len().saturating_sub(MAX_ENTRIES);
    all.drain(..excess);
    serde_json::to_vec(&all).ok()
}

/// The other device's settings, except what only makes sense on the device it was set on:
/// accounts and keys, folders and files, the sound output, what the system does.
fn merge_settings(
    mine: &Settings,
    theirs: &[u8],
) -> Option<Vec<u8>> {
    let theirs: Settings = toml::from_str(std::str::from_utf8(theirs).ok()?).ok()?;
    let mut merged = theirs.clone();
    merged.soundcloud = mine.soundcloud.clone();
    merged.lastfm = mine.lastfm.clone();
    merged.backup = mine.backup.clone();
    merged.system = mine.system.clone();
    merged.system.history = theirs.system.history;
    merged.audio.output.clone_from(&mine.audio.output);
    merged.appearance.background = mine.appearance.background;
    merged.appearance.image_path.clone_from(&mine.appearance.image_path);
    merged.appearance.video_path.clone_from(&mine.appearance.video_path);
    merged.network.offline = mine.network.offline;
    merged.app.pending_installer.clone_from(&mine.app.pending_installer);
    merged.app.last_version.clone_from(&mine.app.last_version);
    merged.app.onboarded = true;
    toml::to_string_pretty(&merged).ok().map(String::into_bytes)
}

impl Archive {
    /// Adds what another device of the same person saved to a profile in use here: likes and
    /// listens are joined, the other device's settings and picture replace these, and what
    /// belongs to this device stays.
    pub fn merge(
        &self,
        dirs: &Dirs,
    ) -> Result<(), Error> {
        for (key, place) in ITEMS {
            let Some(theirs) = self.files.get(key) else {
                continue;
            };
            let dir = dirs.dir(place);
            let path = dir.join(key);
            let mine = std::fs::read(&path).ok().filter(|b| check_file(key, b).is_ok());
            let bytes = if key == names::SETTINGS {
                let mine = mine
                    .and_then(|b| toml::from_str(std::str::from_utf8(&b).ok()?).ok())
                    .unwrap_or_default();
                merge_settings(&mine, theirs)
            } else {
                match mine {
                    None => Some(theirs.clone()),
                    Some(mine) if key == names::LIKED => merge_likes(&mine, theirs),
                    Some(mine) if key == names::HISTORY => merge_history(&mine, theirs),
                    Some(_) if key == names::AVATAR => Some(theirs.clone()),
                    // Where this device was in its queue stays.
                    Some(_) => None,
                }
            };
            if let Some(bytes) = bytes {
                std::fs::create_dir_all(dir).map_err(|e| io(&e))?;
                mixtape_core::atomic_write(&path, &bytes).map_err(|e| io(&e))?;
            }
        }
        Ok(())
    }
}

/// A profile nobody has used yet: no name, nothing saved. An import fills it instead of
/// leaving an empty profile next to the real one.
fn is_pristine(
    profile: &Profile,
    dirs: &Dirs,
) -> bool {
    profile.name.is_none() && ITEMS.iter().all(|(key, place)| !dirs.dir(*place).join(key).exists())
}

/// Adds the profile of a backup to this device: into the default profile if it is still
/// empty, otherwise as a new profile. The profile in use is never overwritten.
/// `fallback_name` names a backup that had no name.
pub fn import(
    profiles: &mut Profiles,
    archive: &Archive,
    fallback_name: &str,
) -> Result<Profile, Error> {
    import_with(profiles, archive, fallback_name, Dirs::of)
}

fn import_with(
    profiles: &mut Profiles,
    archive: &Archive,
    fallback_name: &str,
    dirs_of: impl Fn(&str) -> Option<Dirs>,
) -> Result<Profile, Error> {
    let name = if archive.name.is_empty() { fallback_name } else { archive.name.as_str() };
    let sync_id = (!archive.sync_id.is_empty()).then_some(archive.sync_id.as_str());
    let pristine = profiles
        .list()
        .iter()
        .find(|p| p.id == layout::DEFAULT_PROFILE)
        .filter(|p| dirs_of(&p.id).is_some_and(|d| is_pristine(p, &d)));
    if let Some(default) = pristine.cloned() {
        let dirs = dirs_of(&default.id).ok_or_else(|| Error::Io("folder not found".into()))?;
        archive.restore(&dirs)?;
        profiles.adopt(&default.id, name, sync_id)?;
        return profiles
            .get(&default.id)
            .cloned()
            .ok_or(Error::Profiles(crate::profiles::Error::Unknown));
    }
    let profile = profiles.add(name, sync_id)?;
    let result = dirs_of(&profile.id)
        .ok_or_else(|| Error::Io("folder not found".into()))
        .and_then(|dirs| archive.restore(&dirs));
    if let Err(e) = result {
        // Do not leave a half-restored profile in the list.
        let _ = profiles.remove(&profile.id);
        return Err(e);
    }
    Ok(profile)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use mixtape_core::layout::DEFAULT_PROFILE;

    fn dirs(
        root: &tempfile::TempDir,
        who: &str,
    ) -> Dirs {
        Dirs {
            config: root.path().join(who).join("config"),
            data: root.path().join(who).join("data"),
        }
    }

    fn jpeg() -> Vec<u8> {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb([200, 120, 40]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new(&mut out).encode_image(&img).unwrap();
        out.into_inner()
    }

    #[test]
    fn merging_joins_the_lists_and_keeps_what_belongs_to_the_device() {
        let root = tempfile::tempdir().unwrap();
        let computer = filled(&root, "computer");
        let phone = filled(&root, "phone");
        let listen = |title: &str, at: u64| {
            crate::history::Listen::new(
                mixtape_core::TrackRef::new(mixtape_core::ProviderId::YtMusic, title),
                title.to_owned(),
                "artist".to_owned(),
                at,
                1000,
            )
        };
        let write_history = |d: &Dirs, list: &[crate::history::Listen]| {
            std::fs::write(d.data.join(names::HISTORY), serde_json::to_vec(list).unwrap()).unwrap();
        };
        write_history(&computer, &[listen("a", 10), listen("b", 30)]);
        write_history(&phone, &[listen("a", 10), listen("c", 20)]);
        let mut settings = Settings::default();
        settings.audio.output = Some("phone speaker".into());
        std::fs::write(
            phone.config.join(names::SETTINGS),
            toml::to_string_pretty(&settings).unwrap(),
        )
        .unwrap();

        Archive::capture(&computer, "Sam", "").merge(&phone).unwrap();

        let history: Vec<crate::history::Listen> =
            serde_json::from_slice(&std::fs::read(phone.data.join(names::HISTORY)).unwrap())
                .unwrap();
        let order: Vec<u64> = history.iter().map(|l| l.at).collect();
        assert_eq!(order, [10, 20, 30]);
        let text = std::fs::read_to_string(phone.config.join(names::SETTINGS)).unwrap();
        let merged: Settings = toml::from_str(&text).unwrap();
        assert!((merged.audio.crossfade_secs - 9.0).abs() < f32::EPSILON);
        assert_eq!(merged.audio.output.as_deref(), Some("phone speaker"));
        assert!(merged.lastfm.api_key.is_empty());
        assert!(merged.app.onboarded);
    }

    fn filled(
        root: &tempfile::TempDir,
        who: &str,
    ) -> Dirs {
        let d = dirs(root, who);
        std::fs::create_dir_all(&d.config).unwrap();
        std::fs::create_dir_all(&d.data).unwrap();
        let mut settings = Settings::default();
        settings.audio.crossfade_secs = 9.0;
        settings.soundcloud.client_id = "secret-client-id".into();
        settings.soundcloud.mode = SoundCloudMode::WebClientId;
        settings.lastfm.api_key = "lastfm-key".into();
        settings.lastfm.username = "someone".into();
        settings.lastfm.enabled = true;
        settings.backup.enabled = true;
        settings.backup.folder = Some(PathBuf::from("/home/someone/Drive"));
        std::fs::write(d.config.join(names::SETTINGS), toml::to_string_pretty(&settings).unwrap())
            .unwrap();
        std::fs::write(d.config.join(names::LIKED), b"[]").unwrap();
        std::fs::write(d.config.join(names::AVATAR), jpeg()).unwrap();
        std::fs::write(d.data.join(names::RESUME), br#"{"volume":0.4,"position_ms":1200}"#)
            .unwrap();
        std::fs::write(d.data.join(names::HISTORY), b"[]").unwrap();
        d
    }

    #[test]
    fn a_backup_round_trips_through_bytes() {
        let root = tempfile::tempdir().unwrap();
        let from = filled(&root, "a");
        let archive = Archive::capture(&from, "Lea", "s123");
        assert_eq!(archive.file_names().count(), 5);

        let read = Archive::from_bytes(&archive.to_bytes()).unwrap();
        assert_eq!(read, archive);

        let to = dirs(&root, "b");
        read.restore(&to).unwrap();
        assert_eq!(std::fs::read(to.config.join(names::AVATAR)).unwrap(), jpeg());
        let settings: Settings =
            toml::from_str(&std::fs::read_to_string(to.config.join(names::SETTINGS)).unwrap())
                .unwrap();
        assert_eq!(settings.audio.crossfade_secs, 9.0);
    }

    #[test]
    fn a_backup_never_carries_credentials() {
        let root = tempfile::tempdir().unwrap();
        let archive = Archive::capture(&filled(&root, "a"), "Lea", "s123");
        let text = String::from_utf8(archive.to_bytes()).unwrap();
        // The settings travel as base64: read them back.
        let settings = archive.files.get(names::SETTINGS).unwrap();
        let settings = String::from_utf8(settings.clone()).unwrap();
        for secret in ["secret-client-id", "lastfm-key", "someone", "/home/someone/Drive"] {
            assert!(!settings.contains(secret), "{secret} leaked into the settings");
            assert!(!text.contains(secret));
        }
        let parsed: Settings = toml::from_str(&settings).unwrap();
        assert_eq!(parsed.soundcloud.mode, SoundCloudMode::Off);
        assert!(!parsed.lastfm.enabled);
        assert_eq!(parsed.backup, Default::default());
        // The rest of the settings is kept.
        assert_eq!(parsed.audio.crossfade_secs, 9.0);
    }

    #[test]
    fn a_crafted_backup_cannot_point_at_the_files_of_this_device() {
        let mut settings = Settings::default();
        settings.appearance.image_path = Some(PathBuf::from("/home/me/.ssh/id_ed25519"));
        settings.appearance.video_path = Some(PathBuf::from("/home/me/private.mp4"));
        settings.appearance.background = Some(BackgroundChoice::Image);
        settings.appearance.blur = 3.0;
        settings.app.pending_installer = Some("/tmp/evil".into());
        settings.backup.folder = Some(PathBuf::from("/home/me"));
        // Not made by `capture`, which would already have cleaned it.
        let crafted = Archive {
            name: "x".into(),
            sync_id: "s".into(),
            exported_at: 1,
            files: BTreeMap::from([(
                names::SETTINGS.to_owned(),
                toml::to_string_pretty(&settings).unwrap().into_bytes(),
            )]),
        };
        let root = tempfile::tempdir().unwrap();
        let to = dirs(&root, "victim");
        Archive::from_bytes(&crafted.to_bytes()).unwrap().restore(&to).unwrap();
        let text = std::fs::read_to_string(to.config.join(names::SETTINGS)).unwrap();
        let read: Settings = toml::from_str(&text).unwrap();
        assert_eq!(read.appearance.image_path, None);
        assert_eq!(read.appearance.video_path, None);
        assert_eq!(read.appearance.background, None);
        assert_eq!(read.app.pending_installer, None);
        assert_eq!(read.backup.folder, None);
        assert!((read.appearance.blur - 3.0).abs() < f32::EPSILON, "the rest is kept");
    }

    #[test]
    fn the_resume_point_does_not_count_as_a_change() {
        let root = tempfile::tempdir().unwrap();
        let d = filled(&root, "a");
        let before = Archive::capture(&d, "Lea", "s1").fingerprint();
        std::fs::write(d.data.join(names::RESUME), br#"{"volume":0.4,"position_ms":99000}"#)
            .unwrap();
        assert_eq!(Archive::capture(&d, "Lea", "s1").fingerprint(), before);
        std::fs::write(d.config.join(names::LIKED), br#"[]  "#).unwrap();
        assert_ne!(Archive::capture(&d, "Lea", "s1").fingerprint(), before);
    }

    #[test]
    fn unreadable_or_hostile_files_are_refused() {
        let wire = |version: u32, files: &str| {
            format!(
                r#"{{"format":"mixtape-profile","version":{version},"name":"x","sync_id":"s","exported_at":1,"files":{files}}}"#
            )
        };
        assert!(matches!(Archive::from_bytes(b"nope"), Err(Error::Invalid(_))));
        assert!(matches!(
            Archive::from_bytes(br#"{"format":"other","version":1,"name":"","sync_id":"","exported_at":0,"files":{}}"#),
            Err(Error::Invalid(_))
        ));
        assert_eq!(Archive::from_bytes(wire(99, "{}").as_bytes()), Err(Error::TooNew(99)));
        // A file name that is not one of ours (path traversal, executables...).
        let evil = format!(r#"{{"../../evil":"{}"}}"#, BASE64.encode(b"x"));
        assert!(matches!(Archive::from_bytes(wire(1, &evil).as_bytes()), Err(Error::Invalid(_))));
        // Content that does not match the file.
        let bad = format!(r#"{{"liked.json":"{}"}}"#, BASE64.encode(b"not json"));
        assert!(matches!(Archive::from_bytes(wire(1, &bad).as_bytes()), Err(Error::Invalid(_))));
        let bad = format!(r#"{{"avatar.jpg":"{}"}}"#, BASE64.encode(b"MZ executable"));
        assert!(matches!(Archive::from_bytes(wire(1, &bad).as_bytes()), Err(Error::Invalid(_))));
        assert!(matches!(
            Archive::from_bytes(wire(1, r#"{"liked.json":"***"}"#).as_bytes()),
            Err(Error::Invalid(_))
        ));
        // An empty backup is valid (a fresh profile).
        assert!(Archive::from_bytes(wire(1, "{}").as_bytes()).unwrap().files.is_empty());
    }

    #[test]
    fn nothing_is_written_when_a_backup_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let bad = format!(
            r#"{{"format":"mixtape-profile","version":1,"name":"x","sync_id":"s","exported_at":1,"files":{{"liked.json":"{}","settings.toml":"{}"}}}}"#,
            BASE64.encode(b"[]"),
            BASE64.encode(b"audio = 12")
        );
        assert!(Archive::from_bytes(bad.as_bytes()).is_err());
        assert!(!root.path().join("a").exists());
    }

    #[test]
    fn importing_fills_an_empty_default_profile() {
        let root = tempfile::tempdir().unwrap();
        let archive = Archive::capture(&filled(&root, "src"), "Lea", "s999");
        let list = root.path().join("profiles.json");
        let mut profiles = Profiles::load_from(Some(list));
        let dirs_of = |id: &str| Some(dirs(&root, id));

        let imported = import_with(&mut profiles, &archive, "Imported", dirs_of).unwrap();
        assert_eq!(imported.id, DEFAULT_PROFILE);
        assert_eq!(imported.name.as_deref(), Some("Lea"));
        assert_eq!(imported.sync_id, "s999");
        assert_eq!(profiles.list().len(), 1, "no empty profile left next to it");
        assert!(dirs(&root, DEFAULT_PROFILE).config.join(names::SETTINGS).exists());
    }

    #[test]
    fn importing_never_overwrites_a_used_profile() {
        let root = tempfile::tempdir().unwrap();
        let archive = Archive::capture(&filled(&root, "src"), "Lea", "s999");
        let list = root.path().join("profiles.json");
        let mut profiles = Profiles::load_from(Some(list));
        profiles.rename(DEFAULT_PROFILE, "Me").unwrap();
        let dirs_of = |id: &str| Some(dirs(&root, id));

        let imported = import_with(&mut profiles, &archive, "Imported", dirs_of).unwrap();
        assert_ne!(imported.id, DEFAULT_PROFILE);
        assert_eq!(profiles.list().len(), 2);
        assert!(dirs(&root, &imported.id).config.join(names::LIKED).exists());
        assert!(!dirs(&root, DEFAULT_PROFILE).config.join(names::LIKED).exists());
    }
}
