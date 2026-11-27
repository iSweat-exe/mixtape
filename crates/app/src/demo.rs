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
    pub kind: PlaylistKind,
    pub track_count: u32,
    pub minutes: u32,
    /// Membres (prénoms de `peers()`, `"me"` pour vous), propriétaire en premier.
    pub members: &'static [&'static str],
    pub online: u32,
    pub description: &'static str,
}

/// Origine d'une playlist, pour les filtres de la bibliothèque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistKind {
    Shared,
    Local,
    Imported,
}

/// Détails propres à chaque playlist de démo : genre, (pistes, minutes),
/// membres et pairs en ligne.
fn details(monogram: &str) -> (PlaylistKind, (u32, u32), &'static [&'static str], u32) {
    use PlaylistKind::*;
    match monogram {
        "RD" => (
            Shared,
            (38, 151),
            &["me", "Inès", "Malo", "Jade", "Théo"],
            3,
        ),
        "SI" => (Shared, (52, 198), &["Inès", "me"], 1),
        "FL" => (Shared, (21, 84), &["Théo", "me"], 0),
        "TA" => (Imported, (412, 1525), &["me"], 0),
        "CS" => (Shared, (29, 112), &["Malo", "me"], 0),
        "É6" => (Shared, (64, 247), &["Inès", "Malo", "Jade", "Théo"], 2),
        "DS" => (Local, (17, 69), &["me"], 0),
        _ => (Local, (24, 100), &["me"], 0),
    }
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
                    "Pour les trajets longs, fenêtres ouvertes. Chacun ajoute ce qu’il veut."
                }
                PlaylistKind::Local => "Rangée sur cet appareil, jamais envoyée.",
                PlaylistKind::Imported => "Copie locale de vos titres aimés Spotify.",
            },
        }
    };
    vec![
        p(
            "Mock 1",
            "3 en ligne",
            "38 pistes · avec Inès, Malo, Jade",
            "RD",
            0xF0A23B,
        ),
        p(
            "Mock 2",
            "1 en ligne",
            "52 pistes · avec Inès",
            "SI",
            0xE77B6B,
        ),
        p(
            "Mock 3",
            "Hors ligne",
            "21 pistes · avec Théo",
            "FL",
            0x8FB8A8,
        ),
        p(
            "Spotify",
            "Locale · importée",
            "412 pistes · importée",
            "TA",
            0xB9A6E0,
        ),
        p("SoundCloud", "Locale", "17 pistes · locale", "DS", 0xE8C25A),
        p(
            "Mock 4",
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
        p("Mock 5", "Locale", "33 pistes · locale", "FM", 0x8FB8A8),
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
    Peer::new("iSweat", hex(0x3B5B6E)).online(true)
}

/// Pair de démo par prénom (`"me"` : vous).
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

/// État d'une ligne de playlist partagée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Normal,
    /// Titre Spotify sans Premium : équivalent trouvé ailleurs (score en %).
    NeedsPremium {
        score: u8,
    },
    /// Ajoutée hors ligne, pas encore envoyée aux pairs.
    PendingOffline,
}

#[derive(Debug, Clone)]
pub struct PlaylistTrack {
    pub title: &'static str,
    pub artist: &'static str,
    pub provider: ProviderId,
    pub duration_ms: u64,
    /// Prénom, ou `"me"`.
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
            "Côte Ouest Club",
            Spotify,
            178,
            "Inès",
            Normal,
            "PM",
            0x9DB7D9,
        ),
        t(
            "Lumière de verre",
            "Les Quais Bleus",
            Spotify,
            224,
            "Inès",
            Normal,
            "LV",
            0x8FB8A8,
        ),
        t(
            "Nuit sur la rocade",
            "Marée Basse",
            YtMusic,
            252,
            "Malo",
            Normal,
            "NR",
            0xE8C25A,
        ),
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
        t(
            "Tape 04 (live room)",
            "Odile Ferrant",
            SoundCloud,
            363,
            "Jade",
            Normal,
            "T4",
            0xE77B6B,
        ),
        t(
            "Ressac",
            "Néon Calme",
            YtMusic,
            201,
            "Théo",
            Normal,
            "RE",
            0xB9A6E0,
        ),
        t(
            "Les dunes au ralenti",
            "Sable Gris",
            YtMusic,
            287,
            "me",
            PendingOffline,
            "DR",
            0xC9A27E,
        ),
        t(
            "Station-service, 2 h du matin",
            "Les Quais Bleus",
            Spotify,
            189,
            "Malo",
            Normal,
            "SS",
            0x8FB8A8,
        ),
        t(
            "Phares",
            "Marée Basse",
            YtMusic,
            236,
            "Inès",
            Normal,
            "PH",
            0xE8C25A,
        ),
        t(
            "Retour à vide",
            "Côte Ouest Club",
            Spotify,
            195,
            "Jade",
            Normal,
            "RV",
            0x9DB7D9,
        ),
    ]
}

/// Rôle d'un membre de playlist partagée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Editor,
    Reader,
}

#[derive(Debug, Clone)]
pub struct DemoMember {
    /// Prénom, ou `"me"`.
    pub name: &'static str,
    /// Pour l'accord de « Éditeur » / « Éditrice ».
    pub feminine: bool,
    pub role: Role,
    /// `None` : vous (nombre d'appareils à la place).
    pub link: Option<PeerLink>,
    pub devices: u32,
}

pub fn members() -> Vec<DemoMember> {
    let m = |name, feminine, role, link, devices| DemoMember {
        name,
        feminine,
        role,
        link,
        devices,
    };
    vec![
        m("me", false, Role::Owner, None, 2),
        m("Inès", true, Role::Editor, Some(PeerLink::Direct), 1),
        m("Malo", false, Role::Editor, Some(PeerLink::Relay), 1),
        m("Jade", true, Role::Editor, Some(PeerLink::Direct), 1),
        m(
            "Théo",
            false,
            Role::Reader,
            Some(PeerLink::SeenDaysAgo(3)),
            1,
        ),
    ]
}

/// Entrée de l'historique d'une playlist partagée.
#[derive(Debug, Clone)]
pub struct DemoEvent {
    pub when: &'static str,
    /// Prénom, ou `"me"`.
    pub who: &'static str,
    pub action: &'static str,
}

pub fn history() -> Vec<DemoEvent> {
    let e = |when, who, action| DemoEvent { when, who, action };
    vec![
        e("14:02", "Malo", "a déplacé 2 pistes"),
        e("13:47", "Inès", "a ajouté « Lumière de verre »"),
        e("hier", "Jade", "a rejoint en tant qu’éditrice"),
        e("lun.", "me", "avez retiré 3 pistes"),
    ]
}

/// Sortie audio de démo (le moteur n'énumère pas encore les périphériques).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Speakers,
    Headphones,
    Hdmi,
}

pub const OUTPUTS: [OutputKind; 3] = [
    OutputKind::Speakers,
    OutputKind::Headphones,
    OutputKind::Hdmi,
];

/// Paroles d'exemple de « Lumière de verre » : (début en ms, ligne).
pub fn lyrics() -> Vec<(u64, &'static str)> {
    vec![
        (78_000, "Le quai s’allume avant la nuit"),
        (86_000, "Un verre, un reflet, un cri léger"),
        (96_000, "Je compte les phares dans la pluie"),
        (108_000, "Et chaque lumière me dit : reste"),
        (117_000, "Quelqu’un a laissé la porte ouverte"),
        (126_000, "Sur la route qui ne finit pas"),
        (138_000, "On roule encore, la radio basse"),
        (147_000, "Les quais bleus derrière la glace"),
    ]
}
