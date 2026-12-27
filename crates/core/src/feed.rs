//! Update feed: the JSON that CI generates on every release and the app reads. Defined
//! here so the reader (app), the generator (`cargo run -p xtask -- feed`) and the tests speak the
//! same format.
//!
//! ```json
//! { "schema": 2,
//!   "version": "0.5.0", "notes": "…", "platforms": { … },   // latest stable (older clients)
//!   "channels": {
//!     "stable": { "version": "0.5.0",        "notes": "…", "platforms": { … } },
//!     "rc":     { "version": "0.6.0-rc.1",   "notes": "…", "platforms": { … } },
//!     "beta":   { "version": "0.6.0-beta.3", "notes": "…", "platforms": { … } } } }
//! ```
//!
//! Each channel points to the most recent release **of that channel**. A subscriber to a
//! channel takes, among the entries of the channels it receives ([`Channel::accepts`]),
//! the most recent one newer than its version. The top-level fields repeat the latest
//! stable: a client from before channels keeps working.
//!
//! It is published twice: as it is (`update.json`, for clients up to 1.1.1) and signed
//! (`update.signed.json`, the only one newer clients believe).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::version::{Channel, Version};

/// What the signature of the feed is for (see [`crate::signed`]).
pub const PURPOSE: &str = "mixtape update feed";

/// Version of the feed format.
pub const SCHEMA: u32 = 2;

/// Downloadable file for a platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

/// One release, with its files per platform (`windows-x86_64`…).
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
    /// Latest stable, for clients from before channels.
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub platforms: BTreeMap<String, Asset>,
    #[serde(default)]
    pub channels: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub asset: Asset,
}

impl Feed {
    /// All the feed's entries: the channels, then the top-level fields (old feed).
    fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        let head = Entry {
            version: self.version.clone(),
            notes: self.notes.clone(),
            platforms: self.platforms.clone(),
        };
        self.channels.values().cloned().chain(std::iter::once(head))
    }

    /// The update to offer an install at `current`, subscribed to `channel`, on
    /// `platform`. `None`: nothing newer for it.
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
        // The feed only knows the final 0.5.0: 0.5.0-rc.2 gets it.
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
        // With a newer rc in the feed, we go there (the most recent of the channels received).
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
            r#"{"version":"99.0.0","notes":"Listen together","platforms":{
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
