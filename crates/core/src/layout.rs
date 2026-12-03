//! The app's identity and file locations: **the single source of truth**, shared by the
//! app, its services and the installer.
//!
//! Neither the app nor the installer writes `"mixtape"` or builds a path itself: changing
//! a folder is done here, once, and uninstalling ([`user_data_entries`]) finds exactly
//! what the app writes.

use std::path::PathBuf;

pub const APP_NAME: &str = "Mixtape";
/// Name of the app's folders, under the system data folders.
pub const APP_DIR: &str = "mixtape";
/// App executable (must stay the `[[bin]]` of the `app` crate).
pub const APP_EXE: &str = if cfg!(windows) { "mixtape.exe" } else { "mixtape" };
/// Scheme of the links opened by the system (`mixtape://join/…`).
pub const URL_SCHEME: &str = "mixtape";
/// Service name in the system keyring (streaming service tokens).
pub const KEYRING_SERVICE: &str = "mixtape";

/// File and sub-folder names, grouped together so a duplicate stands out.
pub mod names {
    pub const THEMES: &str = "themes";
    pub const SETTINGS: &str = "settings.toml";
    pub const LIKED: &str = "liked.json";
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
    /// External tools downloaded on demand (yt-dlp).
    pub const TOOLS: &str = "bin";
}

fn app_dir(base: Option<PathBuf>) -> Option<PathBuf> {
    base.map(|b| b.join(APP_DIR))
}

/// Settings and preferences (`%APPDATA%\mixtape`).
pub fn config_dir() -> Option<PathBuf> {
    app_dir(dirs::config_dir())
}

/// User data: playlists, playback resume point (`%APPDATA%\mixtape`).
pub fn data_dir() -> Option<PathBuf> {
    app_dir(dirs::data_dir())
}

/// Data specific to this machine (`%LOCALAPPDATA%\mixtape`).
pub fn local_data_dir() -> Option<PathBuf> {
    app_dir(dirs::data_local_dir())
}

/// Caches, safe to clear without loss (`%LOCALAPPDATA%\mixtape`).
pub fn cache_dir() -> Option<PathBuf> {
    app_dir(dirs::cache_dir())
}

/// Folder proposed by the installer: per user, so no administrator rights are needed.
pub fn default_install_dir() -> Option<PathBuf> {
    local_data_dir()
}

pub fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::THEMES))
}

pub fn settings_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::SETTINGS))
}

pub fn liked_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::LIKED))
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
    let mut entries: Vec<PathBuf> = [config_dir(), data_dir()].into_iter().flatten().collect();
    entries.extend(
        [
            artwork_dir(),
            artwork_index_file(),
            avatars_dir(),
            lyrics_cache_dir(),
            covers_dir(),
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
            config_dir(),
            data_dir(),
            local_data_dir(),
            cache_dir(),
            themes_dir(),
            settings_file(),
            liked_file(),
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
}
