//! Contrat commun aux services audio.
//!
//! Chaque service vit dans son propre crate (`mixtape-spotify`, `mixtape-ytmusic`,
//! `mixtape-soundcloud`) et implémente [`Provider`] : une cassure côté service ne
//! touche qu'un module.

pub mod import;
pub mod matching;

use std::fmt;
use std::io::{Read, Seek};

use async_trait::async_trait;
pub use mixtape_core::{ProviderId, TrackMeta, TrackRef};

/// Client HTTP des services : délai global, et les statuts d'erreur rendus
/// comme réponses (chaque service les traduit lui-même).
pub fn http_agent(timeout: std::time::Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Encodage pour les paramètres d'une URL (RFC 3986 : seuls les caractères
/// non réservés restent tels quels).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Début du message de [`Error::ToolMissing`].
pub const TOOL_MISSING_PREFIX: &str = "outil requis : ";

/// Nom de l'outil manquant, si ce message vient de [`Error::ToolMissing`].
pub fn missing_tool(message: &str) -> Option<&str> {
    message.strip_prefix(TOOL_MISSING_PREFIX)
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("connexion au service requise")]
    NotAuthenticated,
    #[error("un abonnement premium est requis")]
    PremiumRequired,
    #[error("introuvable : {0}")]
    NotFound(String),
    /// Un outil externe facultatif manque (`yt-dlp`) : l'application propose de
    /// l'installer. Le texte commence par [`TOOL_MISSING_PREFIX`], pour que
    /// l'interface le reconnaisse même passé en chaîne.
    #[error("outil requis : {0}")]
    ToolMissing(&'static str),
    #[error("non pris en charge par ce provider : {0}")]
    Unsupported(&'static str),
    #[error("erreur réseau : {0}")]
    Network(String),
    #[error("{0}")]
    Other(String),
}

/// Type de résultat recherché.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Track,
    Album,
    Artist,
    Playlist,
}

/// Référence vers une playlist hébergée par un service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistRef {
    pub provider: ProviderId,
    pub id: String,
    pub title: String,
    pub track_count: Option<u32>,
}

/// Résultat de recherche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Track {
        track: TrackRef,
        meta: TrackMeta,
    },
    Playlist(PlaylistRef),
    Album {
        provider: ProviderId,
        id: String,
        title: String,
        artist: String,
    },
    Artist {
        provider: ProviderId,
        id: String,
        name: String,
    },
}

/// Ce qu'un provider sait faire, pour adapter l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub requires_premium: bool,
    pub requires_login_for_search: bool,
    pub seek: bool,
    pub gapless: bool,
    /// Recherche par ISRC possible (utile au repli entre services).
    pub isrc_search: bool,
}

/// Source audio renvoyée par un provider, à décoder par `mixtape-audio`.
pub enum AudioSource {
    /// Flux HTTP(S) décodable (MP3 progressif…).
    Http {
        url: String,
        headers: Vec<(String, String)>,
    },
    /// Liste de lecture HLS dont les segments sont mis bout à bout.
    Hls {
        url: String,
        headers: Vec<(String, String)>,
        /// Extension du contenu des segments (`mp3`, `m4a`), pour la détection.
        container: Option<String>,
    },
    /// Flux d'octets déjà ouvert, dans un format décodable.
    Reader(Box<dyn Read + Send + Sync>),
    /// Flux repositionnable déjà ouvert (fichier déchiffré à la volée…), de
    /// longueur connue : le déplacement dans la piste fonctionne.
    Media {
        reader: Box<dyn ReadSeek>,
        len: u64,
        /// Extension du format (`ogg`, `mp3`), pour la détection.
        container: Option<String>,
    },
}

/// Lecture avec déplacement, pour [`AudioSource::Media`].
pub trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

impl fmt::Debug for AudioSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // Les en-têtes peuvent contenir des jetons : on n'en affiche que le nombre.
            Self::Http { url, headers } => f
                .debug_struct("Http")
                .field("url", url)
                .field("headers", &headers.len())
                .finish(),
            Self::Hls { url, container, .. } => f
                .debug_struct("Hls")
                .field("url", url)
                .field("container", container)
                .finish(),
            Self::Reader(_) => f.write_str("Reader(..)"),
            Self::Media { len, container, .. } => f
                .debug_struct("Media")
                .field("len", len)
                .field("container", container)
                .finish_non_exhaustive(),
        }
    }
}

/// Façon de se connecter à un service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthKind {
    /// Aucune connexion (service ouvert).
    None,
    /// Clé d'API que l'utilisateur crée lui-même chez le service.
    ApiKey,
    /// OAuth 2 classique (code d'autorisation) avec l'identifiant et le secret
    /// d'une application que l'utilisateur crée lui-même chez le service.
    OAuthCode,
    /// OAuth 2 avec PKCE : navigateur, puis retour sur une adresse locale.
    OAuthPkce,
    /// OAuth « code d'appareil » : l'utilisateur saisit un code sur le site du service.
    DeviceCode,
    /// Cookies d'une session web ouverte dans une fenêtre de connexion
    /// (comme YouTube Music).
    WebviewCookies,
    /// Identifiant public du client web du service (comme le `client_id` de SoundCloud).
    WebClientId,
    /// Adresse d'un serveur et compte (Subsonic, Jellyfin…).
    ServerLogin,
    /// Jeton de développeur que l'utilisateur signe avec sa propre clé privée
    /// (Apple Music).
    DeveloperToken,
}

/// Un mode de connexion proposé par un service.
///
/// Chaque service en déclare un ou deux, l'officiel d'abord ; la page Comptes
/// s'en sert pour proposer le choix et pour signaler les modes non officiels,
/// sans code propre à chaque service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AuthMode {
    pub kind: AuthKind,
    /// `false` : signalé « non officiel » (peut cesser de marcher, CGU du service).
    pub official: bool,
    /// Clé de la phrase d'explication dans les fichiers de langue.
    pub label_key: &'static str,
}

impl AuthMode {
    pub const fn official(kind: AuthKind, label_key: &'static str) -> Self {
        Self {
            kind,
            official: true,
            label_key,
        }
    }

    pub const fn unofficial(kind: AuthKind, label_key: &'static str) -> Self {
        Self {
            kind,
            official: false,
            label_key,
        }
    }
}

/// Où en est l'intégration d'un service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Maturity {
    /// Recherche, lecture et connexion fonctionnent.
    Ready,
    /// Squelette : types, modes de connexion et points d'entrée sont en place,
    /// pas la communication avec le service.
    Planned,
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn capabilities(&self) -> Capabilities;
    /// Modes de connexion, l'officiel d'abord. Vide : aucune connexion.
    fn auth_modes(&self) -> &'static [AuthMode] {
        &[]
    }
    /// Avancement de l'intégration (par défaut : prête).
    fn maturity(&self) -> Maturity {
        Maturity::Ready
    }
    async fn search(&self, query: &str, kind: Kind) -> Result<Vec<Item>>;
    async fn resolve(&self, track: &TrackRef) -> Result<TrackMeta>;
    async fn open_stream(&self, track: &TrackRef) -> Result<AudioSource>;
    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>>;
}
