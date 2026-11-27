//! Données fictives reprises de la maquette, en attendant les vrais providers et
//! la synchronisation. Ce sont des contenus d'exemple, pas des textes d'interface :
//! ils ne passent donc pas par les traductions.

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::Peer;

#[derive(Debug, Clone)]
pub struct DemoPlaylist {
    pub title: &'static str,
    pub status: &'static str,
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
}

const fn hex(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn playlists() -> Vec<DemoPlaylist> {
    let p = |title, status, monogram, color| DemoPlaylist {
        title,
        status,
        monogram,
        color: hex(color),
    };
    vec![
        p("Route du dimanche", "3 en ligne", "RD", 0xF0A23B),
        p("Soirée chez Inès", "1 en ligne", "SI", 0xE77B6B),
        p("Focus du lundi", "Hors ligne", "FL", 0x8FB8A8),
        p("Titres aimés Spotify", "Locale · importée", "TA", 0xB9A6E0),
        p("Découvertes SoundCloud", "Locale", "DS", 0xE8C25A),
        p("Cuisine du samedi", "Hors ligne", "CS", 0x9DB7D9),
        p("Été 2026", "2 en ligne", "É6", 0xC9A27E),
        p("Footing du matin", "Locale", "FM", 0x8FB8A8),
    ]
}

pub fn tracks() -> Vec<DemoTrack> {
    let t = |title, artist, provider, s: u64, monogram, color, added_by| DemoTrack {
        title,
        artist,
        provider,
        duration_ms: s * 1000,
        monogram,
        color: hex(color),
        added_by,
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
        ),
        t(
            "Nuit sur la rocade",
            "Marée Basse",
            YtMusic,
            252,
            "NR",
            0xE8C25A,
            "Malo",
        ),
        t(
            "Tape 04 (live room)",
            "Odile Ferrant",
            SoundCloud,
            363,
            "T4",
            0xE77B6B,
            "Jade",
        ),
        t(
            "Petit matin, grand ciel",
            "Côte Ouest Club",
            Spotify,
            178,
            "PM",
            0x9DB7D9,
            "Inès",
        ),
        t("Ressac", "Néon Calme", YtMusic, 201, "RE", 0xB9A6E0, "Théo"),
    ]
}

pub fn friends() -> Vec<Peer> {
    vec![
        Peer::new("Inès", hex(0x6E4B3B)).online(true),
        Peer::new("Malo", hex(0x3B5B6E)).online(true),
        Peer::new("Jade", hex(0x4E3B6E)).online(true),
        Peer::new("Théo", hex(0x3E3B37)).online(false),
    ]
}

pub fn me() -> Peer {
    Peer::new("Sacha", hex(0x3B5B6E)).online(true)
}
