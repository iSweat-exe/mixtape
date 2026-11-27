//! Réglages enregistrés : `settings.toml` dans le dossier de configuration.
//!
//! Les secrets (secret de l'application SoundCloud) n'y sont jamais écrits : ils
//! vont dans le coffre du système (Gestionnaire d'identification Windows,
//! Trousseau macOS, Secret Service sous Linux).

use std::path::PathBuf;

use mixtape_soundcloud::Credentials;
use serde::{Deserialize, Serialize};

const KEYRING_SERVICE: &str = "mixtape";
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

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub soundcloud: SoundCloudSettings,
}

fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("mixtape").join("settings.toml"))
}

impl Settings {
    /// Réglages enregistrés, ou valeurs par défaut (fichier absent ou illisible).
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("dossier de configuration introuvable")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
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
}

fn entry() -> Option<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, SOUNDCLOUD_SECRET).ok()
}

pub fn load_secret() -> Option<String> {
    entry()?.get_password().ok().filter(|s| !s.is_empty())
}

/// Enregistre (ou efface, si vide) le secret SoundCloud dans le coffre du système.
pub fn store_secret(secret: &str) -> Result<(), String> {
    let entry = entry().ok_or("coffre du système indisponible")?;
    if secret.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    } else {
        entry.set_password(secret).map_err(|e| e.to_string())
    }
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
        };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("mode = \"official\""));
        assert!(
            !text.to_lowercase().contains("secret"),
            "aucun secret dans le fichier"
        );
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
        assert_eq!(
            s.soundcloud_credentials(),
            Some(Credentials::WebClientId("cid".into()))
        );
        s.soundcloud.client_id.clear();
        assert!(s.soundcloud_credentials().is_none());
    }
}
