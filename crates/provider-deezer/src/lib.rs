//! Deezer provider: **skeleton**.
//!
//! This crate fixes the service's place in the application: identifier
//! ([`ProviderId::Deezer`]), sign-in modes (user's app (official), web session cookie
//! (unofficial)), capabilities and entry points of the [`Provider`] trait. The
//! communication with the service is not written: each call answers "not available
//! yet", and Deezer tracks received from a friend go through the fallback to a playable
//! service.
//!
//! Official: OAuth 2 with the app that the user creates at Deezer; the public API only
//! gives metadata and 30 s previews **(to verify: whether new applications can be opened)**.
//! Unofficial: the `arl` cookie of a web session gives the full stream, in a grey zone of
//! the terms of use, with encrypted streams; only add after a legal decision (see
//! `docs/legal/licences-tierces.md`).
//!
//! To finish the integration: fill in [`Deezer`] (search, metadata, streams), set
//! [`Provider::maturity`] to `Ready`, then wire the sign-in into the Accounts page. See
//! `docs/providers-futurs.md`.

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, Maturity, PlaylistRef,
    Provider, ProviderId, Result, TrackMeta, TrackRef,
};

pub const ID: ProviderId = ProviderId::Deezer;

/// Official API address.
pub const API_BASE: &str = "https://api.deezer.com";

/// Sign-in modes, the official one first.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::OAuthCode, "auth-deezer-app"),
    AuthMode::unofficial(AuthKind::WebviewCookies, "auth-deezer-web-session"),
];

const NOT_READY: &str = "Deezer: not available yet";

/// Deezer credentials, provided by the user.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// The user's app (official).
    App { app_id: String, app_secret: String, access_token: Option<String> },
    /// `arl` cookie of a web session (unofficial).
    WebSession { arl: String },
}

// Never log secrets or cookies.
impl std::fmt::Debug for Credentials {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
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

    /// Are credentials stored? (Does not say whether they are valid.)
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
        assert!(matches!(block_on(p.search("x", Kind::Track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.resolve(&track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.open_stream(&track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.user_playlists()), Err(Error::Unsupported(_))));
    }
}
