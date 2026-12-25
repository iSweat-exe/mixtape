//! The app's identity and file locations: **the single source of truth**, shared by the
//! app, its services and the installer.
//!
//! Neither the app nor the installer writes `"mixtape"` or builds a path itself: changing
//! a folder is done here, once, and uninstalling ([`user_data_entries`]) finds exactly
//! what the app writes.

use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

pub const APP_NAME: &str = "Mixtape";
/// Name of the app's folders, under the system data folders.
pub const APP_DIR: &str = "mixtape";
/// App executable (must stay the `[[bin]]` of the `app` crate).
pub const APP_EXE: &str = if cfg!(windows) { "mixtape.exe" } else { "mixtape" };
/// Scheme of the links opened by the system (`mixtape://join/…`).
pub const URL_SCHEME: &str = "mixtape";
/// Service name in the system keyring (streaming service tokens) of the default profile.
/// The other profiles use [`keyring_service`].
pub const KEYRING_SERVICE: &str = "mixtape";
/// Identifier of the profile that owns the data written before profiles existed. Its files
/// stay where they have always been, so nothing is moved when the app is updated.
pub const DEFAULT_PROFILE: &str = "default";

/// File and sub-folder names, grouped together so a duplicate stands out.
pub mod names {
    pub const THEMES: &str = "themes";
    pub const SETTINGS: &str = "settings.toml";
    pub const LIKED: &str = "liked.json";
    pub const PODCASTS: &str = "podcasts.json";
    pub const AVATAR: &str = "avatar.jpg";
    pub const RESUME: &str = "resume.json";
    pub const HISTORY: &str = "history.json";
    pub const IMPORT: &str = "import.json";
    pub const PLAYLISTS: &str = "playlists";
    pub const ARTWORK: &str = "artwork";
    pub const ARTWORK_INDEX: &str = "artwork-index.json";
    pub const AVATARS: &str = "avatars";
    pub const LYRICS: &str = "lyrics";
    pub const COVERS: &str = "covers";
    pub const LOGS: &str = "logs";
    pub const YOUTUBE_CLIENTS: &str = "youtube-clients.json";
    /// External tools downloaded on demand (yt-dlp).
    pub const TOOLS: &str = "bin";
    /// Sub-folder holding the profiles other than the default one.
    pub const PROFILES: &str = "profiles";
    /// List of the profiles of this device.
    pub const PROFILE_LIST: &str = "profiles.json";
}

/// Profile whose data the app reads and writes (`None`: the default one).
static ACTIVE_PROFILE: RwLock<Option<String>> = RwLock::new(None);

/// Chooses the profile whose data every `*_dir` / `*_file` function below points to.
///
/// To be called once at launch, before any user data is read. An identifier that is not
/// a plain name (path separators, dots) is refused, so a profile can never leave its folder.
pub fn set_active_profile(id: &str) -> bool {
    if !is_valid_profile_id(id) {
        return false;
    }
    let value = (id != DEFAULT_PROFILE).then(|| id.to_owned());
    *ACTIVE_PROFILE.write().unwrap_or_else(|e| e.into_inner()) = value;
    true
}

/// The active profile's identifier.
pub fn active_profile() -> String {
    ACTIVE_PROFILE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| DEFAULT_PROFILE.to_owned())
}

/// A profile identifier is a short name of letters, digits, `-` and `_`.
pub fn is_valid_profile_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Service name under which the active profile keeps its secrets in the system vault:
/// each profile has its own streaming service sessions and its own sharing identity.
pub fn keyring_service() -> String {
    match active_profile().as_str() {
        DEFAULT_PROFILE => KEYRING_SERVICE.to_owned(),
        id => format!("{KEYRING_SERVICE}.{id}"),
    }
}

/// Keyring service of a given profile (to erase its secrets when it is deleted).
pub fn keyring_service_of(profile: &str) -> String {
    if profile == DEFAULT_PROFILE {
        KEYRING_SERVICE.to_owned()
    } else {
        format!("{KEYRING_SERVICE}.{profile}")
    }
}

/// The application's own folder, on phones: the system gives one, and there are no others.
static BASE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Keeps every file under `base`. To call before anything is read; only once.
pub fn set_base_dir(base: PathBuf) {
    // A second call would move files already read: it is ignored.
    let _ = BASE_DIR.set(base);
}

fn app_dir(system: Option<PathBuf>) -> Option<PathBuf> {
    BASE_DIR.get().cloned().or(system).map(|b| b.join(APP_DIR))
}

/// Settings shared by every profile of this device (`%APPDATA%\mixtape`): the list of
/// profiles, the user themes.
pub fn root_config_dir() -> Option<PathBuf> {
    app_dir(dirs::config_dir())
}

/// User data shared by every profile of this device (`%APPDATA%\mixtape`).
pub fn root_data_dir() -> Option<PathBuf> {
    app_dir(dirs::data_dir())
}

/// Folder of a profile inside a root folder: the default profile lives in the root itself.
fn profile_dir(
    root: Option<PathBuf>,
    profile: &str,
) -> Option<PathBuf> {
    root.map(|r| if profile == DEFAULT_PROFILE { r } else { r.join(names::PROFILES).join(profile) })
}

/// Settings and preferences of the active profile (`%APPDATA%\mixtape`).
pub fn config_dir() -> Option<PathBuf> {
    profile_dir(root_config_dir(), &active_profile())
}

/// User data of the active profile: playlists, playback resume point
/// (`%APPDATA%\mixtape`).
pub fn data_dir() -> Option<PathBuf> {
    profile_dir(root_data_dir(), &active_profile())
}

/// Settings folder of a given profile.
pub fn config_dir_of(profile: &str) -> Option<PathBuf> {
    profile_dir(root_config_dir(), profile)
}

/// Data folder of a given profile.
pub fn data_dir_of(profile: &str) -> Option<PathBuf> {
    profile_dir(root_data_dir(), profile)
}

/// List of the profiles of this device.
pub fn profiles_file() -> Option<PathBuf> {
    root_config_dir().map(|d| d.join(names::PROFILE_LIST))
}

/// Data specific to this machine (`%LOCALAPPDATA%\mixtape`).
pub fn local_data_dir() -> Option<PathBuf> {
    app_dir(dirs::data_local_dir())
}

/// Caches, safe to clear without loss (`%LOCALAPPDATA%\mixtape`).
pub fn cache_dir() -> Option<PathBuf> {
    // Under the given folder, the caches must not be mistaken for the data.
    match BASE_DIR.get() {
        Some(base) => Some(base.join("cache").join(APP_DIR)),
        None => app_dir(dirs::cache_dir()),
    }
}

/// The user's home folder (where cloud drives usually mount their folder).
pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

/// Folder proposed by the installer: per user, so no administrator rights are needed.
pub fn default_install_dir() -> Option<PathBuf> {
    local_data_dir()
}

/// User themes are shared by every profile.
pub fn themes_dir() -> Option<PathBuf> {
    root_config_dir().map(|d| d.join(names::THEMES))
}

pub fn settings_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::SETTINGS))
}

pub fn liked_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::LIKED))
}

pub fn podcasts_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::PODCASTS))
}

pub fn avatar_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::AVATAR))
}

pub fn resume_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::RESUME))
}

pub fn history_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::HISTORY))
}

pub fn import_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::IMPORT))
}

pub fn playlists_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::PLAYLISTS))
}

pub fn artwork_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::ARTWORK))
}

pub fn artwork_index_file() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::ARTWORK_INDEX))
}

pub fn avatars_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::AVATARS))
}

pub fn lyrics_cache_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::LYRICS))
}

pub fn covers_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::COVERS))
}

/// The last list of YouTube clients that was published (see `mixtape-provider-ytmusic`).
pub fn youtube_clients_file() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::YOUTUBE_CLIENTS))
}

pub fn logs_dir() -> Option<PathBuf> {
    local_data_dir().map(|d| d.join(names::LOGS))
}

pub fn tools_dir() -> Option<PathBuf> {
    local_data_dir().map(|d| d.join(names::TOOLS))
}

/// Everything the app writes outside its install folder, for uninstalling with "don't
/// keep my data".
///
/// The settings and data folders are entirely ours. The local and cache folders may be
/// the install folder itself (the default on Windows), so only their known entries are
/// named.
pub fn user_data_entries() -> Vec<PathBuf> {
    // The roots hold every profile (the default one directly, the others in `profiles/`).
    let mut entries: Vec<PathBuf> =
        [root_config_dir(), root_data_dir()].into_iter().flatten().collect();
    entries.extend(
        [
            artwork_dir(),
            artwork_index_file(),
            avatars_dir(),
            lyrics_cache_dir(),
            covers_dir(),
            youtube_clients_file(),
            logs_dir(),
            tools_dir(),
        ]
        .into_iter()
        .flatten(),
    );
    entries.sort();
    entries.dedup();
    entries
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn every_location_lives_under_the_app_folder() {
        let all = [
            root_config_dir(),
            root_data_dir(),
            profiles_file(),
            config_dir_of("kid"),
            data_dir_of("kid"),
            config_dir(),
            data_dir(),
            local_data_dir(),
            cache_dir(),
            themes_dir(),
            settings_file(),
            liked_file(),
            podcasts_file(),
            avatar_file(),
            resume_file(),
            history_file(),
            import_file(),
            playlists_dir(),
            artwork_dir(),
            artwork_index_file(),
            avatars_dir(),
            lyrics_cache_dir(),
            covers_dir(),
            youtube_clients_file(),
            logs_dir(),
            tools_dir(),
        ];
        for path in all.into_iter().flatten() {
            assert!(
                path.components().any(|c| c.as_os_str() == APP_DIR),
                "{} is not under \"{APP_DIR}\"",
                path.display()
            );
        }
    }

    #[test]
    fn user_data_entries_cover_what_the_app_writes() {
        let entries = user_data_entries();
        for expected in [settings_file(), playlists_dir(), artwork_dir(), logs_dir(), tools_dir()]
            .into_iter()
            .flatten()
        {
            assert!(
                entries.iter().any(|e| expected.starts_with(e)),
                "{} is not removed on uninstall",
                expected.display()
            );
        }
    }

    /// The executable announced here is the one Cargo builds for `app-desktop`.
    #[test]
    fn app_exe_matches_the_app_binary() {
        let manifest = include_str!("../../app-desktop/Cargo.toml");
        let bin = manifest
            .lines()
            .skip_while(|l| l.trim() != "[[bin]]")
            .find_map(|l| l.trim().strip_prefix("name = "))
            .map(|n| n.trim_matches('"'));
        assert_eq!(bin, Some(APP_DIR));
        assert_eq!(APP_EXE.trim_end_matches(".exe"), APP_DIR);
    }

    #[test]
    fn profile_ids_cannot_escape_their_folder() {
        for bad in ["", "..", "a/b", "a\\b", "a.b", "\u{e9}", &"x".repeat(65)] {
            assert!(!is_valid_profile_id(bad), "{bad:?} accepted");
        }
        for good in [DEFAULT_PROFILE, "p-1a2b", "Kid_2"] {
            assert!(is_valid_profile_id(good), "{good:?} refused");
        }
    }

    #[test]
    fn the_default_profile_keeps_the_historical_folders() {
        assert_eq!(config_dir_of(DEFAULT_PROFILE), root_config_dir());
        assert_eq!(data_dir_of(DEFAULT_PROFILE), root_data_dir());
        assert_eq!(keyring_service_of(DEFAULT_PROFILE), KEYRING_SERVICE);
        let other = config_dir_of("kid").unwrap();
        assert!(other.starts_with(root_config_dir().unwrap().join(names::PROFILES)));
        assert_eq!(keyring_service_of("kid"), "mixtape.kid");
        // Every profile is covered by the folders removed on uninstall.
        let entries = user_data_entries();
        assert!(entries.iter().any(|e| other.starts_with(e)));
    }
}
