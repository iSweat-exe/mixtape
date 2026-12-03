//! Réglages enregistrés : `settings.toml` dans le dossier de configuration.
//!
//! Les secrets (secret de l'application SoundCloud, session Google, jetons et
//! identifiants Spotify) n'y sont jamais écrits : ils vont dans le coffre du
//! système (Gestionnaire d'identification Windows, Trousseau macOS, Secret
//! Service sous Linux).

use std::path::PathBuf;

use mixtape_platform::SecretStore;
use mixtape_soundcloud::Credentials;
use serde::{Deserialize, Serialize};

const SOUNDCLOUD_SECRET: &str = "soundcloud-client-secret";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SoundCloudMode {
    #[default]
    Off,
    /// Application SoundCloud de l'utilisateur (identifiant + secret).
    Official,
    /// `client_id` saisi par l'utilisateur pour l'API du site (non officielle).
    WebClientId,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundCloudSettings {
    pub mode: SoundCloudMode,
    /// Identifiant de l'application (mode officiel) ou client_id saisi (mode web).
    pub client_id: String,
}

/// Façon de se connecter à Spotify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpotifyMode {
    /// Application Spotify de l'utilisateur (Client ID) : API Web, puis librespot.
    #[default]
    Official,
    /// librespot seul, sans Client ID (non officiel) : lecture, pas de bibliothèque.
    Unofficial,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotifySettings {
    pub mode: SpotifyMode,
    /// Client ID de l'application Spotify de l'utilisateur (OAuth PKCE : pas de
    /// secret, cet identifiant n'en est pas un).
    pub client_id: String,
}

/// Fond choisi dans Réglages › Apparence (remplace celui du thème).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackgroundChoice {
    /// Pochette de la piste en cours, agrandie et floutée.
    Artwork,
    Image,
    Video,
    /// Visualiseur audio flouté, qui suit le son en cours de lecture.
    Visualizer,
    /// Dégradé aux couleurs du thème.
    Gradient,
    /// Surface seule.
    Plain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    /// `None` : le fond défini par le thème.
    pub background: Option<BackgroundChoice>,
    /// Voile noir posé sur le fond, de 0 à 1.
    pub dim: f32,
    /// Flou en pixels.
    pub blur: f32,
    /// L'accent suit la pochette en cours (avec un garde-fou de contraste).
    pub accent_from_artwork: bool,
    pub reduce_motion: bool,
    /// Image de fond choisie (JPG, PNG, WebP).
    pub image_path: Option<PathBuf>,
    /// Vidéo de fond choisie (MP4, WebM), lue en boucle par `ffmpeg`.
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

/// Réglages › Réseau : partage P2P des playlists.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    /// Relais iroh : ceux de n0 par défaut, ou auto-hébergés.
    pub relay: mixtape_sync::RelayChoice,
    /// Annuaire DNS : `dns.iroh.link` par défaut, ou auto-hébergé.
    pub dns: mixtape_sync::DnsChoice,
    /// Pseudo montré aux membres des playlists partagées.
    pub pseudo: String,
    /// « Travailler hors ligne » : aucune connexion aux pairs.
    pub offline: bool,
}

impl NetworkSettings {
    pub fn config(&self) -> mixtape_sync::NetworkConfig {
        mixtape_sync::NetworkConfig { relay: self.relay.clone(), dns: self.dns.clone(), bind: None }
    }

    pub fn pseudo(&self) -> Option<String> {
        let p = self.pseudo.trim();
        (!p.is_empty()).then(|| p.to_owned())
    }
}

/// Réglages › Sortie audio.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Nom de la sortie choisie ; `None` : la sortie par défaut du système.
    pub output: Option<String>,
}

/// Réglages › Discord : montrer ce qu'on écoute sur son profil (Rich Presence), et quoi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordSettings {
    /// Désactivé par défaut : l'écoute devient visible des autres, à l'utilisateur de le vouloir.
    pub enabled: bool,
    /// Sinon, un texte neutre prend la place du titre.
    pub show_title: bool,
    pub show_artist: bool,
    pub show_album: bool,
    /// Pochette de la piste (à son adresse chez le service), sinon le logo.
    pub show_artwork: bool,
    /// Barre de progression et temps écoulé.
    pub show_progress: bool,
    /// Petite icône du service (Spotify, YouTube Music…).
    pub show_service: bool,
    /// Bouton « Écouter sur… » vers la piste, pour ceux qui la voient.
    pub show_link: bool,
    /// Garder l'activité pendant une pause (elle s'efface seule après dix minutes).
    pub keep_when_paused: bool,
    /// Montrer aussi les fichiers de l'ordinateur.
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

/// État de l'application d'un lancement à l'autre.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Accueil de première ouverture terminé (ou passé).
    pub onboarded: bool,
    /// Dernière version lancée : les Nouveautés s'ouvrent après une mise à jour.
    pub last_version: String,
    /// Couleur de son avatar (index dans la palette de l'accueil).
    pub color: usize,
    /// Installateur téléchargé, à lancer au prochain démarrage.
    pub pending_installer: Option<String>,
    /// Dernière visite de chaque playlist (identifiant → heure).
    pub seen: std::collections::BTreeMap<String, u64>,
    /// « Plus tard » sur l'accueil sans amis.
    pub hide_no_friends: bool,
}

/// Réglages › Notifications : quand prévenir par une notification du système.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    /// Un ami rejoint une playlist (une fois par ami et par jour).
    pub friend_joined: bool,
    /// Nouveaux titres ajoutés (regroupés toutes les 5 minutes).
    pub new_tracks: bool,
    /// Invitation à une écoute synchronisée.
    pub listen_invites: bool,
    /// Conflit de synchronisation (seulement s'il demande un choix).
    pub conflicts: bool,
    /// Connexion perdue (après 60 secondes hors ligne).
    pub connection_lost: bool,
    /// Ne pas déranger pendant la lecture.
    pub quiet_while_playing: bool,
    /// Playlists dont les ajouts ne sont pas notifiés (identifiants).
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
    /// Réglages enregistrés, ou valeurs par défaut. Un fichier illisible est
    /// mis de côté (`settings.toml.bak`) plutôt qu'écrasé au prochain enregistrement.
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
                tracing::warn!("réglages illisibles, mis de côté : {e}");
                let _ = std::fs::rename(&path, path.with_extension("toml.bak"));
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("dossier de configuration introuvable")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(&path, text.as_bytes()).map_err(|e| e.to_string())
    }

    /// Identifiants SoundCloud complets, secret lu dans le coffre du système.
    pub fn soundcloud_credentials(&self) -> Option<Credentials> {
        let s = &self.soundcloud;
        let id = s.client_id.trim();
        if id.is_empty() {
            return None;
        }
        match s.mode {
            SoundCloudMode::Off => None,
            SoundCloudMode::WebClientId => Some(Credentials::WebClientId(id.to_owned())),
            SoundCloudMode::Official => load_secret().map(|client_secret| Credentials::Official {
                client_id: id.to_owned(),
                client_secret,
            }),
        }
    }

    /// Compte Spotify connecté : Client ID et secrets du coffre.
    pub fn spotify_config(&self) -> Option<mixtape_spotify::Config> {
        let client_id = match self.spotify.mode {
            SpotifyMode::Official => {
                let id = self.spotify.client_id.trim();
                if id.is_empty() {
                    return None;
                }
                id.to_owned()
            }
            // Pas d'API Web : aucun Client ID.
            SpotifyMode::Unofficial => String::new(),
        };
        Some(mixtape_spotify::Config {
            client_id,
            secrets: load_spotify_secrets()?,
            // Spotify peut remplacer le jeton de renouvellement : on garde le nouveau.
            on_refresh: Some(std::sync::Arc::new(|token: &str| {
                let _ = store_chunked(SPOTIFY_WEB, Some(token));
            })),
        })
    }
}

/// Le coffre de la plateforme : trousseau de l'OS sur le bureau.
fn secrets() -> &'static dyn SecretStore {
    mixtape_platform::current().secrets.as_ref()
}

pub fn load_secret() -> Option<String> {
    secrets().get(SOUNDCLOUD_SECRET).ok().flatten().filter(|s| !s.is_empty())
}

/// Enregistre (ou efface, si vide) le secret SoundCloud dans le coffre du système.
pub fn store_secret(secret: &str) -> Result<(), String> {
    let result = if secret.is_empty() {
        secrets().delete(SOUNDCLOUD_SECRET)
    } else {
        secrets().set(SOUNDCLOUD_SECRET, secret)
    };
    result.map_err(|e| e.to_string())
}

// ------------------------------------------------------------ Secrets longs

/// Le Gestionnaire d'identification Windows limite un secret à 2 560 octets
/// (1 280 caractères UTF-16) : les secrets longs sont répartis sur plusieurs
/// entrées `<préfixe>-0`, `<préfixe>-1`…
const CHUNK: usize = 1000;
const MAX_CHUNKS: usize = 8;

fn chunk_name(
    prefix: &str,
    i: usize,
) -> String {
    format!("{prefix}-{i}")
}

fn load_chunked(prefix: &str) -> Option<String> {
    let mut text = String::new();
    for i in 0..MAX_CHUNKS {
        match secrets().get(&chunk_name(prefix, i)).ok().flatten() {
            Some(part) => text.push_str(&part),
            None => break,
        }
    }
    (!text.is_empty()).then_some(text)
}

/// Enregistre un secret long (ou l'efface avec `None`).
fn store_chunked(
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
        return Err("secret trop volumineux pour le coffre".into());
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

// ------------------------------------------------------------ YouTube Music

/// Préfixe des entrées du coffre qui gardent les cookies de la session Google.
const YTMUSIC_COOKIES: &str = "ytmusic-cookies";

/// Cookies de la session Google enregistrés, s'il y en a.
pub fn load_ytmusic_cookies() -> Option<mixtape_ytmusic::Cookies> {
    let cookies = mixtape_ytmusic::Cookies(load_chunked(YTMUSIC_COOKIES)?);
    cookies.is_valid().then_some(cookies)
}

/// Enregistre les cookies (ou les efface avec `None`).
pub fn store_ytmusic_cookies(cookies: Option<&mixtape_ytmusic::Cookies>) -> Result<(), String> {
    store_chunked(YTMUSIC_COOKIES, cookies.map(|c| c.0.as_str()))
}

// ------------------------------------------------------------ Spotify

/// Jeton de renouvellement de l'API Web.
const SPOTIFY_WEB: &str = "spotify-web-refresh";
/// Identifiants réutilisables de librespot (lecture).
const SPOTIFY_PLAYBACK: &str = "spotify-playback";

pub fn load_spotify_secrets() -> Option<mixtape_spotify::Secrets> {
    // Connexion non officielle : lecture seule, pas de jeton d'API Web.
    let web_refresh = load_chunked(SPOTIFY_WEB).unwrap_or_default();
    let playback = load_chunked(SPOTIFY_PLAYBACK).map(mixtape_spotify::PlaybackCredentials);
    (!web_refresh.is_empty() || playback.is_some())
        .then_some(mixtape_spotify::Secrets { web_refresh, playback })
}

/// Enregistre les secrets Spotify (ou les efface avec `None`).
pub fn store_spotify_secrets(secrets: Option<&mixtape_spotify::Secrets>) -> Result<(), String> {
    store_chunked(SPOTIFY_WEB, secrets.map(|s| s.web_refresh.as_str()))?;
    store_chunked(SPOTIFY_PLAYBACK, secrets.and_then(|s| s.playback.as_ref()).map(|p| p.0.as_str()))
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
                relay: mixtape_sync::RelayChoice::Custom(vec!["https://relay.example.org".into()]),
                dns: mixtape_sync::DnsChoice::Custom("dns.example.org".into()),
                pseudo: "Inès".into(),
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
        assert!(!text.to_lowercase().contains("secret"), "aucun secret dans le fichier");
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), s);
        // Fichier vide ou partiel : valeurs par défaut.
        assert_eq!(toml::from_str::<Settings>("").unwrap(), Settings::default());
    }

    #[test]
    fn web_mode_needs_only_the_client_id() {
        let mut s = Settings::default();
        assert!(s.soundcloud_credentials().is_none());
        s.soundcloud = SoundCloudSettings {
            mode: SoundCloudMode::WebClientId,
            client_id: "  cid  ".into(),
        };
        assert_eq!(s.soundcloud_credentials(), Some(Credentials::WebClientId("cid".into())));
        s.soundcloud.client_id.clear();
        assert!(s.soundcloud_credentials().is_none());
    }

    #[test]
    fn spotify_needs_a_client_id() {
        let s = Settings::default();
        assert!(s.spotify_config().is_none());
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
