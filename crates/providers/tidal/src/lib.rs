//! Provider Tidal : **squelette**.
//!
//! Ce crate fixe la place du service dans l'application : identifiant
//! ([`ProviderId::Tidal`]), modes de connexion (OAuth PKCE (officiel), code d'appareil (non officiel)), capacités et
//! points d'entrée du trait [`Provider`]. La communication avec le service n'est
//! pas écrite : chaque appel répond « pas encore disponible », et les pistes
//! Tidal reçues d'un ami passent par le repli vers un service jouable.
//!
//! Officiel : l'API de la plateforme développeur de Tidal, OAuth 2 avec PKCE et l'identifiant client de l'utilisateur **(à vérifier : ce que l'API autorise pour la lecture)**. Non officiel : connexion par code d'appareil avec l'identifiant client d'un autre logiciel, comme le fait librespot pour Spotify ; fragile et risqué côté conditions d'utilisation, à n'ajouter qu'après décision juridique.
//!
//! Pour terminer l'intégration : remplir [`Tidal`] (recherche, métadonnées,
//! flux), passer [`Provider::maturity`] à `Ready`, puis brancher la connexion dans
//! la page Comptes. Voir `docs/providers-futurs.md`.

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, Maturity, PlaylistRef,
    Provider, ProviderId, Result, TrackMeta, TrackRef,
};

pub const ID: ProviderId = ProviderId::Tidal;

/// Adresse de l'API officielle (plateforme développeur).
pub const API_BASE: &str = "https://openapi.tidal.com";

/// Modes de connexion, l'officiel d'abord.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::OAuthPkce, "auth-tidal-developer"),
    AuthMode::unofficial(AuthKind::DeviceCode, "auth-tidal-device-code"),
];

const NOT_READY: &str = "Tidal : pas encore disponible";

/// Identifiants Tidal.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// Identifiant client que l'utilisateur crée chez Tidal (officiel, PKCE : pas de secret).
    Developer {
        client_id: String,
        refresh_token: Option<String>,
    },
    /// Session obtenue par code d'appareil (non officiel).
    DeviceSession { refresh_token: String },
}

// Jamais de jeton dans les journaux.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Developer { .. } => f.write_str("Credentials::Developer(..)"),
            Self::DeviceSession { .. } => f.write_str("Credentials::DeviceSession(..)"),
        }
    }
}

#[derive(Debug, Default)]
pub struct Tidal {
    credentials: Option<Credentials>,
}

impl Tidal {
    pub fn new(credentials: Option<Credentials>) -> Self {
        Self { credentials }
    }

    /// Des identifiants sont-ils enregistrés ? (Ne dit pas qu'ils sont valides.)
    pub fn is_configured(&self) -> bool {
        self.credentials.is_some()
    }
}

#[async_trait]
impl Provider for Tidal {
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
        let p = Tidal::new(None);
        assert_eq!(p.id(), ProviderId::Tidal);
        assert!(ProviderId::Tidal.is_planned());
        assert_eq!(p.maturity(), Maturity::Planned);
        assert!(!p.is_configured());
    }

    #[test]
    fn official_mode_comes_first() {
        let modes = Tidal::new(None).auth_modes();
        assert!(modes.first().is_some_and(|m| m.official));
        assert!(modes.iter().any(|m| m.kind == AuthKind::OAuthPkce));
        assert!(modes.iter().any(|m| !m.official && m.kind == AuthKind::DeviceCode));
    }

    #[test]
    fn every_call_says_not_ready() {
        let p = Tidal::new(None);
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
