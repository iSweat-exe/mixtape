//! Saved settings: `settings.toml` in the config directory.
//!
//! Secrets (SoundCloud application secret, Google session, Spotify tokens and credentials)
//! are never written there: they go to the system vault (Windows Credential Manager, macOS
//! Keychain, Secret Service on Linux).

use std::path::PathBuf;

use mixtape_platform::SecretStore;
use serde::{Deserialize, Serialize};

/// Vault entry that keeps the SoundCloud application secret.
pub const SOUNDCLOUD_SECRET: &str = "soundcloud-client-secret";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SoundCloudMode {
    #[default]
    Off,
    /// The user's own SoundCloud application (ID + secret).
    Official,
    /// `client_id` entered by the user for the site's API (unofficial).
    WebClientId,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundCloudSettings {
    pub mode: SoundCloudMode,
    /// Application ID (official mode) or the client_id entered (web mode).
    pub client_id: String,
}

/// How to connect to Spotify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpotifyMode {
    /// The user's own Spotify application (Client ID): Web API, then librespot.
    #[default]
    Official,
    /// librespot alone, without a Client ID (unofficial): playback only, no library.
    Unofficial,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotifySettings {
    pub mode: SpotifyMode,
    /// Client ID of the user's Spotify application (OAuth PKCE: no secret; this ID is not
    /// one).
    pub client_id: String,
}

/// Background chosen in Settings › Appearance (replaces the theme's one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackgroundChoice {
    /// Current track's cover, enlarged and blurred.
    Artwork,
    Image,
    Video,
    /// Blurred audio visualizer, following the sound being played.
    Visualizer,
    /// Gradient in the theme's colors.
    Gradient,
    Plain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    /// `None`: the background defined by the theme.
    pub background: Option<BackgroundChoice>,
    /// Black veil over the background, from 0 to 1.
    pub dim: f32,
    /// Blur in pixels.
    pub blur: f32,
    /// The accent follows the current cover (with a contrast guard).
    pub accent_from_artwork: bool,
    pub reduce_motion: bool,
    /// Chosen background image (JPG, PNG, WebP).
    pub image_path: Option<PathBuf>,
    /// Chosen background video (MP4, WebM), looped by `ffmpeg`.
    pub video_path: Option<PathBuf>,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            background: None,
            dim: 0.35,
            blur: 28.0,
            accent_from_artwork: true,
            reduce_motion: false,
            image_path: None,
            video_path: None,
        }
    }
}

/// Settings › Network: P2P sharing of playlists.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    /// iroh relay: n0's by default, or self-hosted.
    pub relay: mixtape_share::RelayChoice,
    /// DNS directory: `dns.iroh.link` by default, or self-hosted.
    pub dns: mixtape_share::DnsChoice,
    /// Display name shown to members of shared playlists.
    pub pseudo: String,
    /// "Work offline": no connection to peers.
    pub offline: bool,
}

impl NetworkSettings {
    pub fn config(&self) -> mixtape_share::NetworkConfig {
        mixtape_share::NetworkConfig {
            relay: self.relay.clone(),
            dns: self.dns.clone(),
            bind: None,
        }
    }

    pub fn pseudo(&self) -> Option<String> {
        let p = self.pseudo.trim();
        (!p.is_empty()).then(|| p.to_owned())
    }
}

/// Settings › Audio output.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Name of the chosen output; `None`: the system's default output.
    pub output: Option<String>,
}

/// Settings › Discord: show what we listen to on the profile (Rich Presence), and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordSettings {
    /// Off by default: listening becomes visible to others, so the user must opt in.
    pub enabled: bool,
    /// Otherwise a neutral text takes the place of the title.
    pub show_title: bool,
    pub show_artist: bool,
    pub show_album: bool,
    /// Cover of the track (at its address at the service), otherwise the logo.
    pub show_artwork: bool,
    /// Progress bar and elapsed time.
    pub show_progress: bool,
    /// Small service icon (Spotify, YouTube Music…).
    pub show_service: bool,
    /// "Listen on…" button to the track, for those who see it.
    pub show_link: bool,
    /// Keep the activity during a pause (it clears itself after ten minutes).
    pub keep_when_paused: bool,
    /// Also show the computer's local files.
    pub share_local_files: bool,
}

impl Default for DiscordSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            show_title: true,
            show_artist: true,
            show_album: true,
            show_artwork: true,
            show_progress: true,
            show_service: true,
            show_link: true,
            keep_when_paused: true,
            share_local_files: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub soundcloud: SoundCloudSettings,
    pub spotify: SpotifySettings,
    pub appearance: AppearanceSettings,
    pub network: NetworkSettings,
    pub audio: AudioSettings,
    pub notifications: NotificationSettings,
    pub discord: DiscordSettings,
    pub app: AppSettings,
}

/// Application state from one launch to the next.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// First-run welcome completed (or skipped).
    pub onboarded: bool,
    /// Last version launched: What's New opens after an update.
    pub last_version: String,
    /// Color of its avatar (index in the home palette).
    pub color: usize,
    /// Downloaded installer, to launch at the next start.
    pub pending_installer: Option<String>,
    /// Last visit to each playlist (id → time).
    pub seen: std::collections::BTreeMap<String, u64>,
    /// "Later" on the home screen without friends.
    pub hide_no_friends: bool,
}

/// Settings › Notifications: when to notify through a system notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    /// A friend joins a playlist (once per friend per day).
    pub friend_joined: bool,
    /// New tracks added (grouped every 5 minutes).
    pub new_tracks: bool,
    /// Invitation to a synchronized listening session.
    pub listen_invites: bool,
    /// Sync conflict (only when it needs a choice).
    pub conflicts: bool,
    /// Connection lost (after 60 seconds offline).
    pub connection_lost: bool,
    /// Do not disturb during playback.
    pub quiet_while_playing: bool,
    /// Playlists whose additions do not notify (IDs).
    #[serde(default)]
    pub muted_playlists: std::collections::BTreeSet<String>,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            friend_joined: true,
            new_tracks: true,
            listen_invites: true,
            conflicts: true,
            connection_lost: true,
            quiet_while_playing: false,
            muted_playlists: Default::default(),
        }
    }
}

fn path() -> Option<PathBuf> {
    mixtape_core::layout::settings_file()
}

impl Settings {
    /// Saved settings, or defaults. An unreadable file is set aside (`settings.toml.bak`)
    /// rather than overwritten at the next save.
    pub fn load() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        match toml::from_str(&text) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("unreadable settings, set aside: {e}");
                let _ = std::fs::rename(&path, path.with_extension("toml.bak"));
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("config directory not found")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(&path, text.as_bytes()).map_err(|e| e.to_string())
    }
}

/// The platform vault: the OS keychain on desktop.
pub fn secrets() -> &'static dyn SecretStore {
    mixtape_platform::current().secrets.as_ref()
}

pub fn load_secret() -> Option<String> {
    secrets().get(SOUNDCLOUD_SECRET).ok().flatten().filter(|s| !s.is_empty())
}

/// Saves (or deletes, if empty) the SoundCloud secret in the system vault.
pub fn store_secret(secret: &str) -> Result<(), String> {
    let result = if secret.is_empty() {
        secrets().delete(SOUNDCLOUD_SECRET)
    } else {
        secrets().set(SOUNDCLOUD_SECRET, secret)
    };
    result.map_err(|e| e.to_string())
}

/// The Windows Credential Manager limits a secret to 2560 bytes (1280 UTF-16 characters),
/// so long secrets are split across several entries `<prefix>-0`, `<prefix>-1`…
const CHUNK: usize = 1000;
const MAX_CHUNKS: usize = 8;

/// Prefix of the vault entries that keep the Google session cookies.
pub const YTMUSIC_COOKIES: &str = "ytmusic-cookies";
/// Refresh token of the Spotify Web API.
pub const SPOTIFY_WEB: &str = "spotify-web-refresh";
/// Reusable librespot credentials (playback).
pub const SPOTIFY_PLAYBACK: &str = "spotify-playback";

fn chunk_name(
    prefix: &str,
    i: usize,
) -> String {
    format!("{prefix}-{i}")
}

/// Reads a long secret split across several vault entries.
pub fn load_chunked(prefix: &str) -> Option<String> {
    let mut text = String::new();
    for i in 0..MAX_CHUNKS {
        match secrets().get(&chunk_name(prefix, i)).ok().flatten() {
            Some(part) => text.push_str(&part),
            None => break,
        }
    }
    (!text.is_empty()).then_some(text)
}

/// Saves a long secret (or clears it with `None`).
pub fn store_chunked(
    prefix: &str,
    value: Option<&str>,
) -> Result<(), String> {
    for i in 0..MAX_CHUNKS {
        secrets().delete(&chunk_name(prefix, i)).map_err(|e| e.to_string())?;
    }
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Ok(());
    };
    let parts = split_chunks(value);
    if parts.len() > MAX_CHUNKS {
        return Err("secret too large for the vault".into());
    }
    for (i, part) in parts.iter().enumerate() {
        secrets().set(&chunk_name(prefix, i), part).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn split_chunks(value: &str) -> Vec<String> {
    let chars: Vec<char> = value.chars().collect();
    chars.chunks(CHUNK).map(|p| p.iter().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_round_trip_without_secret() {
        let s = Settings {
            soundcloud: SoundCloudSettings {
                mode: SoundCloudMode::Official,
                client_id: "app-id".into(),
            },
            spotify: SpotifySettings {
                mode: SpotifyMode::Unofficial,
                client_id: "spotify-app".into(),
            },
            appearance: AppearanceSettings {
                background: Some(BackgroundChoice::Artwork),
                ..Default::default()
            },
            network: NetworkSettings {
                relay: mixtape_share::RelayChoice::Custom(vec!["https://relay.example.org".into()]),
                dns: mixtape_share::DnsChoice::Custom("dns.example.org".into()),
                pseudo: "Ines".into(),
                offline: true,
            },
            audio: AudioSettings { output: Some("Haut-parleurs".into()) },
            notifications: NotificationSettings {
                new_tracks: false,
                quiet_while_playing: true,
                ..Default::default()
            },
            discord: DiscordSettings { enabled: true, show_album: false, ..Default::default() },
            app: AppSettings {
                onboarded: true,
                last_version: "0.1.0".into(),
                color: 2,
                pending_installer: None,
                seen: Default::default(),
                hide_no_friends: false,
            },
        };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("mode = \"official\""));
        assert!(text.contains("mode = \"unofficial\""));
        assert!(!text.to_lowercase().contains("secret"), "no secret in the file");
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), s);
        // Empty or partial file: default values.
        assert_eq!(toml::from_str::<Settings>("").unwrap(), Settings::default());
    }

    #[test]
    fn spotify_mode_defaults_to_official() {
        let s: Settings = toml::from_str(
            "[spotify]
client_id = \"abc\"
",
        )
        .unwrap();
        assert_eq!(s.spotify.mode, SpotifyMode::Official);
    }

    #[test]
    fn long_secrets_are_split() {
        let long = "é".repeat(CHUNK * 2 + 5);
        let parts = split_chunks(&long);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.chars().count() <= CHUNK));
        assert_eq!(parts.concat(), long);
    }
}
