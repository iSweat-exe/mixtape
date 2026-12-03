//! Fake data taken from the mockup, until the real providers and sync arrive. This
//! is sample content, not interface text: it does not go through translations.

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::Peer;

// The component workshop only reads part of these.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DemoPlaylist {
    pub title: &'static str,
    /// Subtitle in the sidebar ("3 online").
    pub status: &'static str,
    /// Subtitle of the home cards ("38 tracks · with Ines, Malo, Jade").
    pub card_meta: &'static str,
    pub monogram: &'static str,
    pub color: Color,
    pub kind: PlaylistKind,
    pub track_count: u32,
    pub minutes: u32,
    /// Members (first names from `peers()`, `"me"` for you), owner first.
    pub members: &'static [&'static str],
    pub online: u32,
    pub description: &'static str,
}

/// Origin of a playlist, for the library filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistKind {
    Shared,
    Local,
    Imported,
}

/// Details specific to each demo playlist: genre, (tracks, minutes),
/// members and peers online.
fn details(monogram: &str) -> (PlaylistKind, (u32, u32), &'static [&'static str], u32) {
    use PlaylistKind::*;
    match monogram {
        "RD" => (Shared, (38, 151), &["me", "Ines", "Malo", "Jade", "Theo"], 3),
        "SI" => (Shared, (52, 198), &["Ines", "me"], 1),
        "FL" => (Shared, (21, 84), &["Theo", "me"], 0),
        "TA" => (Imported, (412, 1525), &["me"], 0),
        "CS" => (Shared, (29, 112), &["Malo", "me"], 0),
        "S6" => (Shared, (64, 247), &["Ines", "Malo", "Jade", "Theo"], 2),
        "DS" => (Local, (17, 69), &["me"], 0),
        _ => (Local, (24, 100), &["me"], 0),
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DemoTrack {
    pub title: &'static str,
    pub artist: &'static str,
    pub provider: ProviderId,
    pub duration_ms: u64,
    pub monogram: &'static str,
    pub color: Color,
    pub added_by: &'static str,
    /// When the friend added it ("2h", "yesterday").
    pub when: &'static str,
}

/// How a peer is reached (the home "Peers" panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerLink {
    Direct,
    Relay,
    /// Offline, last seen n days ago.
    SeenDaysAgo(u32),
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DemoPeer {
    pub peer: Peer,
    pub link: PeerLink,
}

const fn hex(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn playlists() -> Vec<DemoPlaylist> {
    let p = |title, status, card_meta, monogram: &'static str, color| {
        let (kind, (track_count, minutes), members, online) = details(monogram);
        DemoPlaylist {
            title,
            status,
            card_meta,
            monogram,
            color: hex(color),
            kind,
            track_count,
            minutes,
            members,
            online,
            description: match kind {
                PlaylistKind::Shared => {
                    "For long drives, windows down. Everyone adds what they like."
                }
                PlaylistKind::Local => "Kept on this device, never sent.",
                PlaylistKind::Imported => "Local copy of your liked Spotify tracks.",
            },
        }
    };
    vec![
        p("Mock 1", "3 online", "38 tracks · with Ines, Malo, Jade", "RD", 0xF0A23B),
        p("Mock 2", "1 online", "52 tracks · with Ines", "SI", 0xE77B6B),
        p("Mock 3", "Offline", "21 tracks · with Theo", "FL", 0x8FB8A8),
        p("Spotify", "Local · imported", "412 tracks · imported", "TA", 0xB9A6E0),
        p("SoundCloud", "Local", "17 tracks · local", "DS", 0xE8C25A),
        p("Mock 4", "Offline", "29 tracks · with Malo", "CS", 0x9DB7D9),
        p("Summer 2026", "2 online", "64 tracks · with Ines, Jade", "S6", 0xC9A27E),
        p("Mock 5", "Local", "33 tracks · local", "FM", 0x8FB8A8),
    ]
}

pub fn tracks() -> Vec<DemoTrack> {
    let t = |title, artist, provider, s: u64, monogram, color, added_by, when| DemoTrack {
        title,
        artist,
        provider,
        duration_ms: s * 1000,
        monogram,
        color: hex(color),
        added_by,
        when,
    };
    use ProviderId::*;
    vec![
        t("Glass Light", "The Blue Docks", Spotify, 224, "LV", 0x8FB8A8, "Ines", "2h"),
        t("Night on the Ring Road", "Low Tide", YtMusic, 252, "NR", 0xE8C25A, "Malo", "5h"),
        t(
            "Tape 04 (live room)",
            "Odile Ferrant",
            SoundCloud,
            363,
            "T4",
            0xE77B6B,
            "Jade",
            "yesterday",
        ),
        t(
            "Petit matin, grand ciel",
            "West Coast Club",
            Spotify,
            178,
            "PM",
            0x9DB7D9,
            "Ines",
            "yesterday",
        ),
        t("Backwash", "Calm Neon", YtMusic, 201, "RE", 0xB9A6E0, "Theo", "Mon."),
    ]
}

pub fn peers() -> Vec<DemoPeer> {
    vec![
        DemoPeer {
            peer: Peer::new("Ines", hex(0x6E4B3B)).online(true),
            link: PeerLink::Direct,
        },
        DemoPeer {
            peer: Peer::new("Malo", hex(0x3B5B6E)).online(true),
            link: PeerLink::Relay,
        },
        DemoPeer {
            peer: Peer::new("Jade", hex(0x4E3B6E)).online(true),
            link: PeerLink::Direct,
        },
        DemoPeer {
            peer: Peer::new("Theo", hex(0x3E3B37)).online(false),
            link: PeerLink::SeenDaysAgo(3),
        },
    ]
}

pub fn friends() -> Vec<Peer> {
    peers().into_iter().map(|p| p.peer).collect()
}

pub fn me() -> Peer {
    Peer::new("iSweat", hex(0x3B5B6E)).online(true)
}

/// Demo peer by first name (`"me"`: you).
pub fn peer(name: &str) -> Peer {
    if name == "me" {
        return me();
    }
    peers()
        .into_iter()
        .map(|p| p.peer)
        .find(|p| p.name.as_ref() == name)
        .unwrap_or_else(|| Peer::new(name.to_owned(), hex(0x3E3B37)))
}

/// State of a shared playlist row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Normal,
    /// Spotify track without Premium: equivalent found elsewhere (score in %).
    NeedsPremium {
        score: u8,
    },
    /// Added offline, not yet sent to peers.
    PendingOffline,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PlaylistTrack {
    pub title: &'static str,
    pub artist: &'static str,
    pub provider: ProviderId,
    pub duration_ms: u64,
    /// First name, or `"me"`.
    pub added_by: &'static str,
    pub state: RowState,
}

pub fn playlist_tracks() -> Vec<PlaylistTrack> {
    use ProviderId::*;
    use RowState::*;
    let t = |title, artist, provider, s: u64, added_by, state, _monogram: &str, _color: u32| {
        PlaylistTrack {
            title,
            artist,
            provider,
            duration_ms: s * 1000,
            added_by,
            state,
        }
    };
    vec![
        t(
            "Petit matin, grand ciel",
            "West Coast Club",
            Spotify,
            178,
            "Ines",
            Normal,
            "PM",
            0x9DB7D9,
        ),
        t("Glass Light", "The Blue Docks", Spotify, 224, "Ines", Normal, "LV", 0x8FB8A8),
        t("Night on the Ring Road", "Low Tide", YtMusic, 252, "Malo", Normal, "NR", 0xE8C25A),
        t(
            "Autoroute A84",
            "Bruine",
            Spotify,
            210,
            "Jade",
            NeedsPremium { score: 94 },
            "A8",
            0x9DB7D9,
        ),
        t("Tape 04 (live room)", "Odile Ferrant", SoundCloud, 363, "Jade", Normal, "T4", 0xE77B6B),
        t("Backwash", "Calm Neon", YtMusic, 201, "Theo", Normal, "RE", 0xB9A6E0),
        t("Les dunes au ralenti", "Sable Gris", YtMusic, 287, "me", PendingOffline, "DR", 0xC9A27E),
        t(
            "Station-service, 2 h du matin",
            "The Blue Docks",
            Spotify,
            189,
            "Malo",
            Normal,
            "SS",
            0x8FB8A8,
        ),
        t("Headlights", "Low Tide", YtMusic, 236, "Ines", Normal, "PH", 0xE8C25A),
        t("Empty Return", "West Coast Club", Spotify, 195, "Jade", Normal, "RV", 0x9DB7D9),
    ]
}

/// Sample lyrics, word by word: each line is sung over its whole duration (minus a
/// pause before the next), words evenly spaced.
pub fn lyric_lines() -> Vec<crate::lyrics::Line> {
    use crate::lyrics::{Line, Word};
    let raw = lyrics();
    raw.iter()
        .enumerate()
        .map(|(i, (start, text))| {
            let end = raw.get(i + 1).map_or(start + 6_000, |(next, _)| next.saturating_sub(800));
            let parts: Vec<&str> = text.split(' ').collect();
            let each = end.saturating_sub(*start) / parts.len().max(1) as u64;
            let words = parts
                .iter()
                .enumerate()
                .map(|(k, w)| Word {
                    text: if k + 1 < parts.len() { format!("{w} ") } else { (*w).to_owned() },
                    start_ms: start + each * k as u64,
                    end_ms: Some(start + each * (k as u64 + 1)),
                })
                .collect();
            Line {
                start_ms: *start,
                end_ms: Some(end),
                text: (*text).to_owned(),
                words,
            }
        })
        .collect()
}

/// Sample lyrics for "Glass Light": (start in ms, line).
pub fn lyrics() -> Vec<(u64, &'static str)> {
    vec![
        (78_000, "The dock lights up before night"),
        (86_000, "A glass, a reflection, a light cry"),
        (96_000, "I count the headlights in the rain"),
        (108_000, "And every light tells me: stay"),
        (117_000, "Someone left the door open"),
        (126_000, "On the road that never ends"),
        (138_000, "We drive on, the radio low"),
        (147_000, "The blue docks behind the glass"),
    ]
}
