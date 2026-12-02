//! Flux de mises à jour : le JSON que la CI génère à chaque publication et que
//! l'application lit. Défini ici pour que le lecteur (app), le générateur
//! (`mixtape-pack feed`) et les tests parlent du même format.
//!
//! ```json
//! { "schema": 2,
//!   "version": "0.5.0", "notes": "…", "platforms": { … },   // dernier stable (anciens clients)
//!   "channels": {
//!     "stable": { "version": "0.5.0",        "notes": "…", "platforms": { … } },
//!     "rc":     { "version": "0.6.0-rc.1",   "notes": "…", "platforms": { … } },
//!     "beta":   { "version": "0.6.0-beta.3", "notes": "…", "platforms": { … } } } }
//! ```
//!
//! Chaque canal désigne la plus récente publication **de ce canal**. Un abonné à
//! un canal prend, parmi les entrées des canaux qu'il reçoit ([`Channel::accepts`]),
//! la plus récente qui dépasse sa version. Les champs de tête reprennent le
//! dernier stable : un client d'avant les canaux continue de fonctionner.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::version::{Channel, Version};

/// Version du format du flux.
pub const SCHEMA: u32 = 2;

/// Fichier téléchargeable pour une plateforme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

/// Une publication, avec ses fichiers par plateforme (`windows-x86_64`…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub platforms: BTreeMap<String, Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feed {
    #[serde(default)]
    pub schema: u32,
    /// Dernier stable, pour les clients d'avant les canaux.
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub platforms: BTreeMap<String, Asset>,
    #[serde(default)]
    pub channels: BTreeMap<String, Entry>,
}

/// Mise à jour proposée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub asset: Asset,
}

impl Feed {
    /// Toutes les entrées du flux : les canaux, puis les champs de tête (flux ancien).
    fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        let head = Entry {
            version: self.version.clone(),
            notes: self.notes.clone(),
            platforms: self.platforms.clone(),
        };
        self.channels.values().cloned().chain(std::iter::once(head))
    }

    /// La mise à jour à proposer à une installation en `current`, abonnée à
    /// `channel`, sur `platform`. `None` : rien de plus récent pour elle.
    pub fn update_for(
        &self,
        current: &str,
        channel: Channel,
        platform: &str,
    ) -> Option<Release> {
        let current = Version::parse(current)?;
        self.entries()
            .filter_map(|entry| {
                let version = Version::parse(&entry.version)?;
                let asset = entry.platforms.get(platform)?.clone();
                let wanted = channel.accepts(version.channel()) && version > current;
                wanted.then_some((version, entry, asset))
            })
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, entry, asset)| Release { version: entry.version, notes: entry.notes, asset })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            url: format!("https://x/{name}"),
            sha256: "ab".into(),
            size: 10,
        }
    }

    fn entry(version: &str) -> Entry {
        let platforms = BTreeMap::from([("windows-x86_64".to_owned(), asset(version))]);
        Entry {
            version: version.into(),
            notes: format!("notes {version}"),
            platforms,
        }
    }

    fn feed() -> Feed {
        let channels = ["0.5.0", "0.6.0-rc.1", "0.6.0-beta.3", "0.7.0-alpha.2", "0.7.0-dev.9"]
            .iter()
            .map(|v| (Version::parse(v).unwrap().channel().to_string(), entry(v)))
            .collect();
        let stable = entry("0.5.0");
        Feed {
            schema: SCHEMA,
            version: stable.version,
            notes: stable.notes,
            platforms: stable.platforms,
            channels,
        }
    }

    fn pick(
        current: &str,
        channel: Channel,
    ) -> Option<String> {
        feed().update_for(current, channel, "windows-x86_64").map(|r| r.version)
    }

    #[test]
    fn stable_users_only_get_stable() {
        assert_eq!(pick("0.4.0", Channel::Stable).as_deref(), Some("0.5.0"));
        assert_eq!(pick("0.5.0", Channel::Stable), None);
    }

    #[test]
    fn prerelease_channels_receive_themselves_and_the_more_stable() {
        assert_eq!(pick("0.5.0", Channel::Rc).as_deref(), Some("0.6.0-rc.1"));
        assert_eq!(pick("0.5.0", Channel::Beta).as_deref(), Some("0.6.0-rc.1"));
        assert_eq!(pick("0.5.0", Channel::Alpha).as_deref(), Some("0.7.0-alpha.2"));
        assert_eq!(pick("0.5.0", Channel::Dev).as_deref(), Some("0.7.0-alpha.2"));
        assert_eq!(pick("0.7.0-alpha.2", Channel::Dev), None);
    }

    #[test]
    fn a_prerelease_user_moves_to_the_final_version() {
        // Le flux ne connaît que le 0.5.0 final : la 0.5.0-rc.2 y passe.
        let stable = entry("0.5.0");
        let only_stable = Feed {
            schema: SCHEMA,
            version: stable.version,
            notes: stable.notes,
            platforms: stable.platforms,
            channels: BTreeMap::new(),
        };
        let found = only_stable.update_for("0.5.0-rc.2", Channel::Rc, "windows-x86_64");
        assert_eq!(found.map(|r| r.version).as_deref(), Some("0.5.0"));
        // Avec un rc plus récent au flux, on y va (le plus récent des canaux reçus).
        assert_eq!(pick("0.5.0-rc.2", Channel::Rc).as_deref(), Some("0.6.0-rc.1"));
        assert_eq!(pick("0.6.0-beta.1", Channel::Beta).as_deref(), Some("0.6.0-rc.1"));
    }

    #[test]
    fn a_platform_without_an_asset_gets_nothing() {
        assert!(feed().update_for("0.1.0", Channel::Stable, "linux-x86_64").is_none());
    }

    #[test]
    fn reads_the_legacy_feed_without_channels() {
        let feed: Feed = serde_json::from_str(
            r#"{"version":"99.0.0","notes":"Écouter ensemble","platforms":{
                "windows-x86_64":{"url":"https://x/a.exe","sha256":"ab","size":10}}}"#,
        )
        .unwrap();
        let release = feed.update_for("0.4.0", Channel::Stable, "windows-x86_64").unwrap();
        assert_eq!(release.asset.url, "https://x/a.exe");
        assert!(feed.update_for("99.0.0", Channel::Stable, "windows-x86_64").is_none());
    }

    #[test]
    fn serialises_and_reads_back() {
        let json = serde_json::to_string(&feed()).unwrap();
        assert_eq!(serde_json::from_str::<Feed>(&json).unwrap(), feed());
    }
}
