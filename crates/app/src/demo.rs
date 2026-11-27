//! Données fictives reprises de la maquette, en attendant les vrais providers et
//! la synchronisation. Ce sont des contenus d'exemple, pas des textes d'interface :
//! ils ne passent donc pas par les traductions.

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::Peer;

#[derive(Debug, Clone)]
pub struct DemoPlaylist {
    pub title: &'static str,
    /// Sous-titre dans la barre latérale (« 3 en ligne »).
    pub status: &'static str,
    /// Sous-titre des cartes de l'accueil (« 38 pistes · avec Inès, Malo, Jade »).
    pub card_meta: &'static str,
    pub monogram: &'static str,
    pub color: Color,
}

#[derive(Debug, Clone)]
pub struct DemoTrack {
    pub title: &'static str,
    pub artist: &'static str,
    pub provider: ProviderId,
    pub duration_ms: u64,
    pub monogram: &'static str,
    pub color: Color,
    pub added_by: &'static str,
    /// Quand l'ami l'a ajoutée (« 2 h », « hier »).
    pub when: &'static str,
}

/// Comment un pair est joint (panneau « Pairs » de l'accueil).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerLink {
    Direct,
    Relay,
    /// Hors ligne, vu il y a n jours.
    SeenDaysAgo(u32),
}

#[derive(Debug, Clone)]
pub struct DemoPeer {
    pub peer: Peer,
    pub link: PeerLink,
}

const fn hex(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn playlists() -> Vec<DemoPlaylist> {
    let p = |title, status, card_meta, monogram, color| DemoPlaylist {
        title,
        status,
        card_meta,
        monogram,
        color: hex(color),
    };
    vec![
        p(
            "Route du dimanche",
            "3 en ligne",
            "38 pistes · avec Inès, Malo, Jade",
            "RD",
            0xF0A23B,
        ),
        p(
            "Soirée chez Inès",
            "1 en ligne",
            "52 pistes · avec Inès",
            "SI",
            0xE77B6B,
        ),
        p(
            "Focus du lundi",
            "Hors ligne",
            "21 pistes · avec Théo",
            "FL",
            0x8FB8A8,
        ),
        p(
            "Titres aimés Spotify",
            "Locale · importée",
            "412 pistes · importée",
            "TA",
            0xB9A6E0,
        ),
        p(
            "Découvertes SoundCloud",
            "Locale",
            "17 pistes · locale",
            "DS",
            0xE8C25A,
        ),
        p(
            "Cuisine du samedi",
            "Hors ligne",
            "29 pistes · avec Malo",
            "CS",
            0x9DB7D9,
        ),
        p(
            "Été 2026",
            "2 en ligne",
            "64 pistes · avec Inès, Jade",
            "É6",
            0xC9A27E,
        ),
        p(
            "Footing du matin",
            "Locale",
            "33 pistes · locale",
            "FM",
            0x8FB8A8,
        ),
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
        t(
            "Lumière de verre",
            "Les Quais Bleus",
            Spotify,
            224,
            "LV",
            0x8FB8A8,
            "Inès",
            "2 h",
        ),
        t(
            "Nuit sur la rocade",
            "Marée Basse",
            YtMusic,
            252,
            "NR",
            0xE8C25A,
            "Malo",
            "5 h",
        ),
        t(
            "Tape 04 (live room)",
            "Odile Ferrant",
            SoundCloud,
            363,
            "T4",
            0xE77B6B,
            "Jade",
            "hier",
        ),
        t(
            "Petit matin, grand ciel",
            "Côte Ouest Club",
            Spotify,
            178,
            "PM",
            0x9DB7D9,
            "Inès",
            "hier",
        ),
        t(
            "Ressac",
            "Néon Calme",
            YtMusic,
            201,
            "RE",
            0xB9A6E0,
            "Théo",
            "lun.",
        ),
    ]
}

pub fn peers() -> Vec<DemoPeer> {
    vec![
        DemoPeer {
            peer: Peer::new("Inès", hex(0x6E4B3B)).online(true),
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
            peer: Peer::new("Théo", hex(0x3E3B37)).online(false),
            link: PeerLink::SeenDaysAgo(3),
        },
    ]
}

pub fn friends() -> Vec<Peer> {
    peers().into_iter().map(|p| p.peer).collect()
}

pub fn me() -> Peer {
    Peer::new("Sacha", hex(0x3B5B6E)).online(true)
}
