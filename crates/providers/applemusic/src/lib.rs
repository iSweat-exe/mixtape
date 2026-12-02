//! Provider Apple Music : **squelette**.
//!
//! Ce crate fixe la place du service dans l'application : identifiant
//! ([`ProviderId::AppleMusic`]), modes de connexion (jeton de développeur signé par l'utilisateur), capacités et
//! points d'entrée du trait [`Provider`]. La communication avec le service n'est
//! pas écrite : chaque appel répond « pas encore disponible », et les pistes
//! Apple Music reçues d'un ami passent par le repli vers un service jouable.
//!
//! Officiel : l'API Apple Music demande un jeton de développeur (JWT ES256) que l'utilisateur signe avec sa propre clé MusicKit (compte développeur Apple), puis un jeton d'utilisateur. Pas de mode non officiel prévu. **Point dur** : le flux audio est protégé (DRM) et n'est lu que par les kits d'Apple ; tant qu'aucune voie légale de lecture n'existe pour un lecteur Rust, ce provider restera limité à la recherche, aux métadonnées et aux playlists, et la lecture passera par le repli.
//!
//! Pour terminer l'intégration : remplir [`AppleMusic`] (recherche, métadonnées,
//! flux), passer [`Provider::maturity`] à `Ready`, puis brancher la connexion dans
//! la page Comptes. Voir `docs/providers-futurs.md`.

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, Maturity, PlaylistRef,
    Provider, ProviderId, Result, TrackMeta, TrackRef,
};

pub const ID: ProviderId = ProviderId::AppleMusic;

/// Adresse de l'API officielle (MusicKit).
pub const API_BASE: &str = "https://api.music.apple.com/v1";

/// Modes de connexion, l'officiel d'abord.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::DeveloperToken, "auth-applemusic-musickit"),
];

const NOT_READY: &str = "Apple Music : pas encore disponible";

/// Identifiants Apple Music, fournis par l'utilisateur.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// Clé MusicKit de l'utilisateur : le jeton de développeur est signé ici.
    DeveloperToken {
        team_id: String,
        key_id: String,
        /// Clé privée `.p8` (PEM).
        private_key: String,
        /// Jeton d'utilisateur (bibliothèque, playlists), une fois autorisé.
        user_token: Option<String>,
    },
}

// Jamais de clé ni de jeton dans les journaux.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credentials::DeveloperToken(..)")
    }
}

#[derive(Debug, Default)]
pub struct AppleMusic {
    credentials: Option<Credentials>,
}

impl AppleMusic {
    pub fn new(credentials: Option<Credentials>) -> Self {
        Self { credentials }
    }

    /// Des identifiants sont-ils enregistrés ? (Ne dit pas qu'ils sont valides.)
    pub fn is_configured(&self) -> bool {
        self.credentials.is_some()
    }
}

#[async_trait]
impl Provider for AppleMusic {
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
        Err(Error::Unsupported("Apple Music : flux protégé (DRM), lecture impossible hors des kits d'Apple"))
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
        let p = AppleMusic::new(None);
        assert_eq!(p.id(), ProviderId::AppleMusic);
        assert!(ProviderId::AppleMusic.is_planned());
        assert_eq!(p.maturity(), Maturity::Planned);
        assert!(!p.is_configured());
    }

    #[test]
    fn official_mode_comes_first() {
        let modes = AppleMusic::new(None).auth_modes();
        assert!(modes.first().is_some_and(|m| m.official));
        assert!(modes.iter().any(|m| m.kind == AuthKind::DeveloperToken));
    }

    #[test]
    fn every_call_says_not_ready() {
        let p = AppleMusic::new(None);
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
