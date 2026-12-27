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

/// Deezer: public catalog, no account.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeezerSettings {
    /// Include Deezer in the search.
    pub enabled: bool,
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
    /// Name shown to friends. Empty: the name of the profile.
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

/// Settings › Audio › Equalizer: ten bands and a preamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqualizerSettings {
    pub enabled: bool,
    /// Gain applied before the filters, in dB.
    pub preamp_db: f32,
    /// Gain of each band, in dB (31 Hz to 16 kHz).
    pub gains_db: [f32; mixtape_audio::EQ_BANDS],
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            preamp_db: 0.0,
            gains_db: [0.0; mixtape_audio::EQ_BANDS],
        }
    }
}

impl EqualizerSettings {
    /// The preset whose curve is the current one, if any (nothing is stored: moving a band
    /// by hand leaves the preset, moving it back finds it again).
    pub fn preset(&self) -> Option<mixtape_audio::EqPreset> {
        mixtape_audio::EqPreset::matching(&self.gains_db)
    }

    /// The settings as the engine takes them.
    pub fn engine(&self) -> mixtape_audio::EqSettings {
        mixtape_audio::EqSettings {
            enabled: self.enabled,
            preamp_db: self.preamp_db,
            gains_db: self.gains_db,
        }
        .clamped()
    }

    /// Takes the curve of a preset (and its automatic preamp). The equalizer is turned on,
    /// except for the flat preset.
    pub fn apply_preset(
        &mut self,
        preset: mixtape_audio::EqPreset,
    ) {
        let s = preset.settings();
        self.gains_db = s.gains_db;
        self.preamp_db = s.preamp_db;
        self.enabled = s.enabled;
    }

    /// A band moved by hand: the curve no longer belongs to a preset.
    pub fn set_band(
        &mut self,
        band: usize,
        gain_db: f32,
    ) {
        if let Some(slot) = self.gains_db.get_mut(band) {
            *slot = gain_db.clamp(-mixtape_audio::EQ_RANGE_DB, mixtape_audio::EQ_RANGE_DB);
            self.enabled = true;
        }
    }
}

/// Settings › Audio: output, crossfade, equalizer, loudness, speed and pitch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Name of the chosen output; `None`: the system's default output.
    pub output: Option<String>,
    /// Crossfade between two tracks.
    pub crossfade: bool,
    /// Length of the crossfade, in seconds.
    pub crossfade_secs: f32,
    /// Same loudness for every track.
    pub normalize: bool,
    /// Peak limiter, so that the equalizer's boosts do not clip.
    pub limiter: bool,
    pub equalizer: EqualizerSettings,
    /// Playback speed (1.0: normal).
    pub speed: f32,
    /// The pitch stays the same when the speed changes.
    pub preserve_pitch: bool,
    /// Pitch shift in semitones.
    pub semitones: f32,
    /// When the queue ends, go on with recommended tracks. It was off by default under its
    /// first name, `radio`: the new one turns it on for everybody, once.
    #[serde(rename = "keep_playing")]
    pub radio: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            output: None,
            crossfade: true,
            crossfade_secs: Self::DEFAULT_CROSSFADE_SECS,
            normalize: false,
            limiter: true,
            equalizer: EqualizerSettings::default(),
            speed: 1.0,
            preserve_pitch: true,
            semitones: 0.0,
            radio: true,
        }
    }
}

impl AudioSettings {
    pub const DEFAULT_CROSSFADE_SECS: f32 = 5.0;
    pub const MIN_CROSSFADE_SECS: f32 = 1.0;
    pub const MAX_CROSSFADE_SECS: f32 = 12.0;

    /// Length of the crossfade the engine must use: zero when it is off.
    pub fn crossfade_length(&self) -> std::time::Duration {
        if !self.crossfade || self.crossfade_secs.is_nan() {
            return std::time::Duration::ZERO;
        }
        let secs = self.crossfade_secs.clamp(Self::MIN_CROSSFADE_SECS, Self::MAX_CROSSFADE_SECS);
        std::time::Duration::from_secs_f32(secs)
    }

    /// Speed and pitch as the engine takes them.
    pub fn tuning(&self) -> mixtape_audio::Tuning {
        mixtape_audio::Tuning {
            speed: self.speed,
            preserve_pitch: self.preserve_pitch,
            semitones: self.semitones,
        }
        .clamped()
    }
}

/// Settings › System: what the app does with the rest of the computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemSettings {
    /// Media keys and the system's now-playing controls.
    pub media_keys: bool,
    /// Icon in the notification area, with a quick menu.
    pub tray_icon: bool,
    /// Playback shortcuts that work even when the window is not focused.
    pub global_shortcuts: bool,
    /// Remember what was listened to (history and statistics, on this device only).
    pub history: bool,
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            media_keys: true,
            tray_icon: false,
            global_shortcuts: false,
            history: true,
        }
    }
}

/// Settings › Last.fm: scrobbling. The account password is never kept: only the session key
/// Last.fm hands back, in the system vault.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LastfmSettings {
    pub enabled: bool,
    /// The user's own Last.fm application (they create it on last.fm/api).
    pub api_key: String,
    /// Account name, shown once connected.
    pub username: String,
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
    pub deezer: DeezerSettings,
    pub spotify: SpotifySettings,
    pub appearance: AppearanceSettings,
    pub network: NetworkSettings,
    pub audio: AudioSettings,
    pub system: SystemSettings,
    pub lastfm: LastfmSettings,
    pub notifications: NotificationSettings,
    pub discord: DiscordSettings,
    pub app: AppSettings,
    pub backup: BackupSettings,
}

/// Settings › Profile: automatic backup of the profile to a folder that a cloud service
/// (Google Drive, OneDrive, Dropbox, iCloud Drive…) keeps in sync.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    /// Write the backup by itself (at launch, then when something changed, and on quit).
    pub enabled: bool,
    /// Synchronized folder the backup goes to.
    pub folder: Option<PathBuf>,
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
    /// Whether settings were saved once: not on the very first launch.
    pub fn saved() -> bool {
        path().is_some_and(|p| p.exists())
    }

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
/// Shared secret of the user's own Last.fm application.
pub const LASTFM_SHARED: &str = "lastfm-shared";
/// Session key Last.fm handed back after the sign-in (the password is never kept).
pub const LASTFM_SESSION: &str = "lastfm-session";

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

/// Saves a long secret (or clears it with `None`). When the vault refuses, the secret saved
/// before is put back.
pub fn store_chunked(
    prefix: &str,
    value: Option<&str>,
) -> Result<(), String> {
    store_chunked_in(secrets(), prefix, value)
}

fn store_chunked_in(
    vault: &dyn SecretStore,
    prefix: &str,
    value: Option<&str>,
) -> Result<(), String> {
    let parts = split_chunks(value.unwrap_or_default());
    if parts.len() > MAX_CHUNKS {
        return Err("secret too large for the vault".into());
    }
    let mut before = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let name = chunk_name(prefix, i);
        // An entry that cannot be read could not be put back: nothing is written over it.
        let written = vault.get(&name).and_then(|old| {
            before.push(old);
            vault.set(&name, part)
        });
        if let Err(e) = written {
            for (i, old) in before.iter().enumerate() {
                let name = chunk_name(prefix, i);
                // Best effort: the first error is the one to tell.
                let _ = match old {
                    Some(old) => vault.set(&name, old),
                    None => vault.delete(&name),
                };
            }
            return Err(e.to_string());
        }
    }
    // Only now: what is left of a longer secret.
    for i in parts.len()..MAX_CHUNKS {
        vault.delete(&chunk_name(prefix, i)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn split_chunks(value: &str) -> Vec<String> {
    let chars: Vec<char> = value.chars().collect();
    chars.chunks(CHUNK).map(|p| p.iter().collect()).collect()
}

#[cfg(test)]
mod tests {
    use mixtape_platform::{Error, MemorySecrets, Result};

    use super::*;

    /// A vault that refuses to write one entry.
    struct Refusing(MemorySecrets, &'static str);

    impl SecretStore for Refusing {
        fn get(
            &self,
            name: &str,
        ) -> Result<Option<String>> {
            self.0.get(name)
        }

        fn set(
            &self,
            name: &str,
            secret: &str,
        ) -> Result<()> {
            if name == self.1 {
                return Err(Error::Unavailable("locked".into()));
            }
            self.0.set(name, secret)
        }

        fn delete(
            &self,
            name: &str,
        ) -> Result<()> {
            self.0.delete(name)
        }
    }

    fn chunks(vault: &dyn SecretStore) -> Vec<String> {
        (0..MAX_CHUNKS)
            .filter_map(|i| vault.get(&chunk_name("k", i)).unwrap())
            .collect()
    }

    #[test]
    fn a_shorter_secret_leaves_nothing_of_the_longer_one() {
        let vault = MemorySecrets::default();
        store_chunked_in(&vault, "k", Some(&"a".repeat(CHUNK * 3))).unwrap();
        assert_eq!(chunks(&vault).len(), 3);
        store_chunked_in(&vault, "k", Some("short")).unwrap();
        assert_eq!(chunks(&vault), ["short"]);
        let huge = "a".repeat(CHUNK * MAX_CHUNKS + 1);
        assert!(store_chunked_in(&vault, "k", Some(&huge)).is_err());
        assert_eq!(chunks(&vault), ["short"], "refused before anything is touched");
        store_chunked_in(&vault, "k", None).unwrap();
        assert!(chunks(&vault).is_empty());
    }

    #[test]
    fn a_failed_write_keeps_the_former_secret() {
        let old = [("k-0", "old 0"), ("k-1", "old 1")];
        let vault = Refusing(MemorySecrets::default(), "k-1");
        for (name, part) in old {
            vault.0.set(name, part).unwrap();
        }
        assert!(store_chunked_in(&vault, "k", Some(&"n".repeat(CHUNK * 2))).is_err());
        assert_eq!(chunks(&vault), ["old 0", "old 1"]);
    }

    #[test]
    fn toml_round_trip_without_secret() {
        let s = Settings {
            soundcloud: SoundCloudSettings {
                mode: SoundCloudMode::Official,
                client_id: "app-id".into(),
            },
            deezer: DeezerSettings { enabled: true },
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
            audio: AudioSettings {
                output: Some("Haut-parleurs".into()),
                crossfade: false,
                crossfade_secs: 8.0,
                normalize: true,
                equalizer: EqualizerSettings {
                    enabled: true,
                    preamp_db: -3.0,
                    gains_db: [3.0, 2.0, 0.0, 0.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0],
                },
                speed: 1.25,
                preserve_pitch: false,
                semitones: -2.0,
                radio: false,
                ..Default::default()
            },
            system: SystemSettings {
                media_keys: false,
                tray_icon: true,
                global_shortcuts: true,
                history: false,
            },
            lastfm: LastfmSettings {
                enabled: true,
                api_key: "abc123".into(),
                username: "ines".into(),
            },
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
            backup: BackupSettings { enabled: true, folder: Some(PathBuf::from("/drive/Mixtape")) },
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
    fn audio_defaults_keep_the_old_behaviour_except_the_crossfade_and_what_follows() {
        let s: Settings = toml::from_str("[audio]\noutput = \"Casque\"\nradio = false\n").unwrap();
        assert_eq!(s.audio.output.as_deref(), Some("Casque"));
        assert!(s.audio.crossfade, "the crossfade is on by default");
        assert!(s.audio.limiter);
        assert!(!s.audio.normalize);
        assert!(!s.audio.equalizer.enabled);
        assert!(s.audio.tuning().is_neutral());
        assert!(s.audio.radio, "on by default, even where the former setting was off");
        assert_eq!(s.audio.crossfade_length(), std::time::Duration::from_secs(5));
    }

    #[test]
    fn crossfade_length_is_zero_when_off_and_always_in_range() {
        let mut a = AudioSettings { crossfade: false, ..Default::default() };
        assert_eq!(a.crossfade_length(), std::time::Duration::ZERO);
        a.crossfade = true;
        a.crossfade_secs = 99.0;
        assert_eq!(a.crossfade_length(), std::time::Duration::from_secs(12));
        a.crossfade_secs = 0.0;
        assert_eq!(a.crossfade_length(), std::time::Duration::from_secs(1));
        a.crossfade_secs = f32::NAN;
        assert_eq!(a.crossfade_length(), std::time::Duration::ZERO);
    }

    #[test]
    fn equalizer_follows_presets_and_manual_changes() {
        let mut eq = EqualizerSettings::default();
        eq.apply_preset(mixtape_audio::EqPreset::Rock);
        assert!(eq.enabled);
        assert_eq!(eq.preset(), Some(mixtape_audio::EqPreset::Rock));
        assert!(eq.preamp_db < 0.0, "the automatic preamp leaves room for the boosts");
        // Moving a band by hand leaves the preset.
        eq.set_band(3, 6.0);
        assert_eq!(eq.preset(), None);
        assert_eq!(eq.gains_db[3], 6.0);
        // Moving it back brings the preset back.
        eq.set_band(3, mixtape_audio::EqPreset::Rock.gains_db()[3]);
        assert_eq!(eq.preset(), Some(mixtape_audio::EqPreset::Rock));
        // Out of range, unknown band.
        eq.set_band(0, 99.0);
        assert_eq!(eq.gains_db[0], mixtape_audio::EQ_RANGE_DB);
        eq.set_band(42, 1.0);
        assert_eq!(eq.engine().gains_db[0], mixtape_audio::EQ_RANGE_DB);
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
