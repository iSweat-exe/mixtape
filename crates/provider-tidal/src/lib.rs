//! Tidal provider: **skeleton**.
//!
//! This crate fixes the service's place in the application: identifier
//! ([`ProviderId::Tidal`]), sign-in modes (OAuth PKCE (official), device code
//! (unofficial)), capabilities and entry points of the [`Provider`] trait. The
//! communication with the service is not written: each call answers "not available
//! yet", and Tidal tracks received from a friend go through the fallback to a playable
//! service.
//!
//! Official: Tidal's developer platform API, OAuth 2 with PKCE and the user's client ID
//! **(to verify: what the API allows for playback)**. Unofficial: device-code sign-in
//! with another software's client ID, as librespot does for Spotify; fragile and risky
//! regarding the terms of use, only add after a legal decision.
//!
//! To finish the integration: fill in [`Tidal`] (search, metadata, streams), set
//! [`Provider::maturity`] to `Ready`, then wire the sign-in into the Accounts page. See
//! `docs/providers-futurs.md`.

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, Maturity, PlaylistRef,
    Provider, ProviderId, Result, TrackMeta, TrackRef,
};

pub const ID: ProviderId = ProviderId::Tidal;

/// Official API address (developer platform).
pub const API_BASE: &str = "https://openapi.tidal.com";

/// Sign-in modes, the official one first.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::OAuthPkce, "auth-tidal-developer"),
    AuthMode::unofficial(AuthKind::DeviceCode, "auth-tidal-device-code"),
];

const NOT_READY: &str = "Tidal: not available yet";

/// Tidal credentials.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// Client ID that the user creates at Tidal (official, PKCE: no secret).
    Developer { client_id: String, refresh_token: Option<String> },
    /// Session obtained by device code (unofficial).
    DeviceSession { refresh_token: String },
}

// Never log tokens.
impl std::fmt::Debug for Credentials {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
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

    /// Are credentials stored? (Does not say whether they are valid.)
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

    async fn search(
        &self,
        _query: &str,
        _kind: Kind,
    ) -> Result<Vec<Item>> {
        Err(Error::Unsupported(NOT_READY))
    }

    async fn resolve(
        &self,
        _track: &TrackRef,
    ) -> Result<TrackMeta> {
        Err(Error::Unsupported(NOT_READY))
    }

    async fn open_stream(
        &self,
        _track: &TrackRef,
    ) -> Result<AudioSource> {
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
        assert!(matches!(block_on(p.search("x", Kind::Track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.resolve(&track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.open_stream(&track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.user_playlists()), Err(Error::Unsupported(_))));
    }
}
