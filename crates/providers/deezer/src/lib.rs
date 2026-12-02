//! Provider Deezer : **squelette**.
//!
//! Ce crate fixe la place du service dans l'application : identifiant
//! ([`ProviderId::Deezer`]), modes de connexion (application de l'utilisateur (officiel), cookie de session web (non officiel)), capacités et
//! points d'entrée du trait [`Provider`]. La communication avec le service n'est
//! pas écrite : chaque appel répond « pas encore disponible », et les pistes
//! Deezer reçues d'un ami passent par le repli vers un service jouable.
//!
//! Officiel : OAuth 2 avec l'application que l'utilisateur crée chez Deezer ; l'API publique ne donne que les métadonnées et des extraits de 30 s **(à vérifier : ouverture de nouvelles applications)**. Non officiel : le cookie `arl` d'une session web donne le flux complet, dans une zone grise des conditions d'utilisation, avec des flux chiffrés ; à n'ajouter qu'après décision juridique (voir `.dev/licences-tierces.md`).
//!
//! Pour terminer l'intégration : remplir [`Deezer`] (recherche, métadonnées,
//! flux), passer [`Provider::maturity`] à `Ready`, puis brancher la connexion dans
//! la page Comptes. Voir `docs/providers-futurs.md`.

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, Maturity, PlaylistRef,
    Provider, ProviderId, Result, TrackMeta, TrackRef,
};

pub const ID: ProviderId = ProviderId::Deezer;

/// Adresse de l'API officielle.
pub const API_BASE: &str = "https://api.deezer.com";

/// Modes de connexion, l'officiel d'abord.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::OAuthCode, "auth-deezer-app"),
    AuthMode::unofficial(AuthKind::WebviewCookies, "auth-deezer-web-session"),
];

const NOT_READY: &str = "Deezer : pas encore disponible";

/// Identifiants Deezer, fournis par l'utilisateur.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// Application de l'utilisateur (officiel).
    App {
        app_id: String,
        app_secret: String,
        access_token: Option<String>,
    },
    /// Cookie `arl` d'une session web (non officiel).
    WebSession { arl: String },
}

// Jamais de secret ni de cookie dans les journaux.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::App { .. } => f.write_str("Credentials::App(..)"),
            Self::WebSession { .. } => f.write_str("Credentials::WebSession(..)"),
        }
    }
}

#[derive(Debug, Default)]
pub struct Deezer {
    credentials: Option<Credentials>,
}

impl Deezer {
    pub fn new(credentials: Option<Credentials>) -> Self {
        Self { credentials }
    }

    /// Des identifiants sont-ils enregistrés ? (Ne dit pas qu'ils sont valides.)
    pub fn is_configured(&self) -> bool {
        self.credentials.is_some()
    }
}

#[async_trait]
impl Provider for Deezer {
    fn id(&self) -> ProviderId {
        ID
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            requires_premium: true,
            requires_login_for_search: true,
            seek: true,
            gapless: false,
            isrc_search: true,
        }
    }

    fn auth_modes(&self) -> &'static [AuthMode] {
        AUTH_MODES
    }

    fn maturity(&self) -> Maturity {
        Maturity::Planned
    }

    async fn search(&self, _query: &str, _kind: Kind) -> Result<Vec<Item>> {
        Err(Error::Unsupported(NOT_READY))
    }

    async fn resolve(&self, _track: &TrackRef) -> Result<TrackMeta> {
        Err(Error::Unsupported(NOT_READY))
    }

    async fn open_stream(&self, _track: &TrackRef) -> Result<AudioSource> {
        Err(Error::Unsupported(NOT_READY))
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Err(Error::Unsupported(NOT_READY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;

    #[test]
    fn is_declared_as_planned() {
        let p = Deezer::new(None);
        assert_eq!(p.id(), ProviderId::Deezer);
        assert!(ProviderId::Deezer.is_planned());
        assert_eq!(p.maturity(), Maturity::Planned);
        assert!(!p.is_configured());
    }

    #[test]
    fn official_mode_comes_first() {
        let modes = Deezer::new(None).auth_modes();
        assert!(modes.first().is_some_and(|m| m.official));
        assert!(modes.iter().any(|m| m.kind == AuthKind::OAuthCode));
        assert!(modes.iter().any(|m| !m.official && m.kind == AuthKind::WebviewCookies));
    }

    #[test]
    fn every_call_says_not_ready() {
        let p = Deezer::new(None);
        let track = TrackRef::new(ID, "1");
        assert!(matches!(
            block_on(p.search("x", Kind::Track)),
            Err(Error::Unsupported(_))
        ));
        assert!(matches!(
            block_on(p.resolve(&track)),
            Err(Error::Unsupported(_))
        ));
        assert!(matches!(
            block_on(p.open_stream(&track)),
            Err(Error::Unsupported(_))
        ));
        assert!(matches!(
            block_on(p.user_playlists()),
            Err(Error::Unsupported(_))
        ));
    }
}
