//! Apple Music provider: **skeleton**.
//!
//! This crate fixes the service's place in the application: identifier
//! ([`ProviderId::AppleMusic`]), sign-in modes (developer token signed by the user),
//! capabilities and entry points of the [`Provider`] trait. The communication with the
//! service is not written: each call answers "not available yet", and Apple Music
//! tracks received from a friend go through the fallback to a playable service.
//!
//! Official: the Apple Music API requires a developer token (ES256 JWT) that the user
//! signs with their own MusicKit key (Apple developer account), then a user token. No
//! unofficial mode is planned. **Hard point**: the audio stream is protected (DRM) and
//! can only be played by Apple's kits; until a legal playback path exists for a Rust
//! player, this provider stays limited to search, metadata and playlists, and playback
//! goes through the fallback.
//!
//! To finish the integration: fill in [`AppleMusic`] (search, metadata, streams), set
//! [`Provider::maturity`] to `Ready`, then wire the sign-in into the Accounts page. See
//! `docs/providers-futurs.md`.

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, Maturity, PlaylistRef,
    Provider, ProviderId, Result, TrackMeta, TrackRef,
};

pub const ID: ProviderId = ProviderId::AppleMusic;

/// Official API address (MusicKit).
pub const API_BASE: &str = "https://api.music.apple.com/v1";

/// Sign-in modes, the official one first.
pub const AUTH_MODES: &[AuthMode] =
    &[AuthMode::official(AuthKind::DeveloperToken, "auth-applemusic-musickit")];

const NOT_READY: &str = "Apple Music: not available yet";

/// Apple Music credentials, provided by the user.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// The user's MusicKit key: the developer token is signed here.
    DeveloperToken {
        team_id: String,
        key_id: String,
        /// Private `.p8` key (PEM).
        private_key: String,
        /// User token (library, playlists), once authorized.
        user_token: Option<String>,
    },
}

// Never log keys or tokens.
impl std::fmt::Debug for Credentials {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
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

    /// Are credentials stored? (Does not say whether they are valid.)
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
        Err(Error::Unsupported(
            "Apple Music: protected stream (DRM), playback only possible with Apple's own kits",
        ))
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
        assert!(matches!(block_on(p.search("x", Kind::Track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.resolve(&track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.open_stream(&track)), Err(Error::Unsupported(_))));
        assert!(matches!(block_on(p.user_playlists()), Err(Error::Unsupported(_))));
    }
}
