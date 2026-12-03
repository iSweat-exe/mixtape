//! Friends: presence, shared playlists, recent additions and the local log of
//! listens done together.
//!
//! A "friend" is a member of at least one playlist shared with us. Nothing is
//! requested from a server: presence (what they listen to, their services)
//! travels over sync connections already open, and the rest is derived from
//! playlists. The listen log stays on this device.

use std::collections::{BTreeMap, HashMap};

use iroh_base::PublicKey;
use mixtape_core::TrackRef;
use serde::{Deserialize, Serialize};

use crate::acl::PlaylistId;
use crate::listen::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// Direct connection (hole punching succeeded, or local network).
    Direct,
    Relay,
    Connecting,
    Offline,
}

/// Version of the sync / listening protocol spoken by this build. Raise it when a change would
/// make older builds misbehave (peers that predate the field announce `0`).
pub const PROTOCOL_VERSION: u32 = 1;

/// This build's version, announced to peers (display only: `PROTOCOL_VERSION` decides).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// How a peer's protocol compares to ours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Compat {
    /// Same protocol (or unknown, as long as the peer has not announced itself).
    #[default]
    Compatible,
    /// The peer runs an older build than ours.
    PeerOlder,
    /// The peer runs a newer build than ours.
    PeerNewer,
}

impl Compat {
    pub fn of(peer_proto: u32) -> Self {
        match peer_proto.cmp(&PROTOCOL_VERSION) {
            std::cmp::Ordering::Equal => Self::Compatible,
            std::cmp::Ordering::Less => Self::PeerOlder,
            std::cmp::Ordering::Greater => Self::PeerNewer,
        }
    }

    pub fn is_mismatch(self) -> bool {
        self != Self::Compatible
    }
}

/// Presence announced to connected peers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    /// Protocol version of the sender (`0`: build that does not announce it).
    #[serde(default)]
    pub proto: u32,
    /// Application version of the sender, for display.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app_version: String,
    pub pseudo: Option<String>,
    /// Track being listened to, if any (never a local file).
    pub listening: Option<Track>,
    /// Connected services (ids such as `spotify`, `ytmusic`...).
    pub providers: Vec<String>,
    /// Profile picture: small JPEG or PNG image (see [`AVATAR_MAX_BYTES`]).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::codec::b64_opt")]
    pub avatar: Option<Vec<u8>>,
}

/// Maximum size of a received profile picture: larger ones are ignored.
pub const AVATAR_MAX_BYTES: usize = 64 * 1024;

/// Synchronized listen that ended, kept on this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenRecord {
    /// Main title heard (or the session's title).
    pub title: String,
    pub users: Vec<PublicKey>,
    pub started_ms: u64,
    pub minutes: u32,
    #[serde(default)]
    pub playlist: Option<PlaylistId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocialLog {
    #[serde(default)]
    pub listens: Vec<ListenRecord>,
    /// Removed friends: no longer shown.
    #[serde(default)]
    pub removed: Vec<PublicKey>,
    /// Members banned from a playlist we own: excluded, and never re-invited
    /// (neither by hand nor by the automatic offer of "Friends" playlists).
    #[serde(default)]
    pub banned: Vec<(PlaylistId, PublicKey)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonPlaylist {
    pub id: PlaylistId,
    pub title: String,
    pub track_count: usize,
    pub members: Vec<(PublicKey, Option<String>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedTrack {
    pub track: TrackRef,
    pub playlist: PlaylistId,
    pub playlist_title: String,
    pub at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub user: PublicKey,
    pub pseudo: Option<String>,
    /// Link to one of their devices, if connected.
    pub link: Option<LinkKind>,
    pub listening: Option<TrackRef>,
    pub providers: Vec<String>,
    /// Last profile picture received, if any.
    pub avatar: Option<Vec<u8>>,
    /// Protocol of their build compared to ours (`Compatible` while unknown).
    pub compat: Compat,
    /// Their application version, once announced.
    pub app_version: Option<String>,
    pub playlists: Vec<CommonPlaylist>,
    /// Tracks they added to our shared playlists, newest first.
    pub added: Vec<AddedTrack>,
    /// Synchronized listens done together in the last 7 days.
    pub listens_this_week: u32,
}

impl Friend {
    pub fn online(&self) -> bool {
        matches!(self.link, Some(LinkKind::Direct | LinkKind::Relay))
    }
}

pub const WEEK_MS: u64 = 7 * 24 * 3600 * 1000;

pub fn build_friends<'a>(
    me: &PublicKey,
    playlists: impl Iterator<Item = &'a crate::playlist::SharedPlaylist>,
    links: &HashMap<PublicKey, LinkKind>,
    presence: &HashMap<PublicKey, Presence>,
    log: &SocialLog,
    now_ms: u64,
) -> Vec<Friend> {
    let mut friends: BTreeMap<[u8; 32], Friend> = BTreeMap::new();
    for pl in playlists {
        let view = pl.view();
        let members: Vec<(PublicKey, Option<String>)> =
            view.members.iter().map(|m| (m.user, m.pseudo.clone())).collect();
        for m in &view.members {
            if &m.user == me || log.removed.contains(&m.user) {
                continue;
            }
            let f = friends.entry(*m.user.as_bytes()).or_insert_with(|| Friend {
                user: m.user,
                pseudo: None,
                link: links.get(&m.user).copied(),
                listening: None,
                providers: Vec::new(),
                avatar: None,
                compat: Compat::Compatible,
                app_version: None,
                playlists: Vec::new(),
                added: Vec::new(),
                listens_this_week: 0,
            });
            if f.pseudo.is_none() {
                f.pseudo = m.pseudo.clone();
            }
            f.playlists.push(CommonPlaylist {
                id: view.id,
                title: view.title.clone(),
                track_count: view.tracks.len(),
                members: members.clone(),
            });
            for t in view.tracks.iter().filter(|t| t.added_by == Some(m.user)) {
                f.added.push(AddedTrack {
                    track: t.track.clone(),
                    playlist: view.id,
                    playlist_title: view.title.clone(),
                    at_ms: t.added_at_ms,
                });
            }
        }
    }
    let mut out: Vec<Friend> = friends.into_values().collect();
    for f in &mut out {
        if let Some(p) = presence.get(&f.user) {
            if p.pseudo.is_some() {
                f.pseudo = p.pseudo.clone();
            }
            f.listening = p.listening.as_ref().map(|t| t.0.clone());
            f.providers = p.providers.clone();
            f.avatar = p.avatar.clone();
            f.compat = Compat::of(p.proto);
            f.app_version = Some(p.app_version.clone()).filter(|v| !v.is_empty());
        }
        f.added.sort_by_key(|a| std::cmp::Reverse(a.at_ms));
        f.listens_this_week = log
            .listens
            .iter()
            .filter(|l| now_ms.saturating_sub(l.started_ms) < WEEK_MS && l.users.contains(&f.user))
            .count() as u32;
    }
    out.sort_by(|a, b| b.online().cmp(&a.online()).then(a.pseudo.cmp(&b.pseudo)));
    out
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn peer_protocol_is_compared_to_ours() {
        assert_eq!(Compat::of(PROTOCOL_VERSION), Compat::Compatible);
        assert_eq!(Compat::of(PROTOCOL_VERSION + 1), Compat::PeerNewer);
        // Build that predates the announcement.
        assert_eq!(Compat::of(0), Compat::PeerOlder);
    }

    #[test]
    fn presence_from_an_older_build_still_decodes() {
        let legacy = r#"{"pseudo":"marc","listening":null,"providers":["ytmusic"]}"#;
        let presence: Presence = serde_json::from_str(legacy).unwrap();
        assert_eq!(presence.proto, 0);
        assert!(presence.app_version.is_empty());
        assert!(Compat::of(presence.proto).is_mismatch());
    }
}
