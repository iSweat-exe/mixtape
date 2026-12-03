//! Spotify provider.
//!
//! - Metadata, playlists and liked tracks: Web API, with the Client ID of the user's
//!   Spotify application (OAuth PKCE, no secret).
//! - Playback: librespot, with its own connection. Spotify reserves it for Premium
//!   accounts; a free account keeps the Web API, and its tracks go through the
//!   cross-service fallback.
//! - [`public`]: public metadata of a track from its link, without an account
//!   (cross-service fallback).
//!
//! Two ways to sign in, like SoundCloud:
//!
//! - **Official**: the user's Spotify application (Client ID, PKCE) for the Web API,
//!   then librespot for playback ([`login`]).
//! - **Unofficial**: librespot alone, without a Client ID ([`login_playback`]). Playback
//!   works (Premium account), metadata goes through [`public`]; no playlists or liked
//!   tracks. It relies on another software's client ID and may stop working if Spotify
//!   changes its protocol.
//!
//! Secrets (refresh token, librespot credentials) are returned to the caller, which keeps
//! them in the system keychain.

mod isolated;
mod oauth;
mod playback;
pub mod public;
pub mod web;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, PlaylistRef, Provider,
    ProviderId, Result, TrackMeta, TrackRef,
};
use tokio::runtime::Runtime;

pub use isolated::{LOGIN_ARG, run_child as run_login_child};
pub use playback::PlaybackCredentials;
pub use web::{Account, OnRefreshToken, Playlist, PlaylistPage, Product, Track, WebApi};

pub const ID: ProviderId = ProviderId::Spotify;

/// Redirect address to register in the user's Spotify application.
pub fn redirect_uri() -> String {
    oauth::Client {
        client_id: "",
        port: web::REDIRECT_PORT,
        path: web::REDIRECT_PATH,
    }
    .redirect_uri()
}

/// Secrets to keep in the system keychain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Secrets {
    /// Web API refresh token.
    pub web_refresh: String,
    /// Reusable librespot credentials (absent for a free account).
    pub playback: Option<PlaybackCredentials>,
}

/// What the app knows about playback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackStatus {
    /// Playback available (or not yet verified).
    Ready,
    /// Free account: Spotify refuses playback.
    PremiumRequired,
    /// No librespot credentials.
    Unavailable,
    /// The librespot connection failed.
    Failed(String),
}

/// Result of a successful sign-in (at least the Web API).
#[derive(Debug, Clone)]
pub struct LoginOutcome {
    pub secrets: Secrets,
    pub account: Account,
    pub playback: PlaybackStatus,
}

/// Full sign-in: Web API (the user's Client ID), then playback (librespot) if the
/// account is Premium. Two pages open in the browser.
/// Blocking: run in the background; `cancel` interrupts the wait.
pub fn login(
    client_id: &str,
    cancel: &AtomicBool,
) -> Result<LoginOutcome> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(Error::Other("Spotify Client ID missing".into()));
    }
    let client = oauth::Client {
        client_id,
        port: web::REDIRECT_PORT,
        path: web::REDIRECT_PATH,
    };
    let token = oauth::authorize(&client, web::SCOPES, cancel)?;
    let api = WebApi::new(client_id.to_owned(), token, None);
    let account = api.account()?;
    let (playback, credentials) = match account.product {
        Product::Free => (PlaybackStatus::PremiumRequired, None),
        Product::Premium => {
            let result = playback::runtime().and_then(|rt| playback::login(&rt, cancel));
            match result {
                Ok(p) if p.premium == Some(false) => (PlaybackStatus::PremiumRequired, None),
                Ok(p) => (PlaybackStatus::Ready, Some(p.credentials)),
                Err(Error::PremiumRequired) => (PlaybackStatus::PremiumRequired, None),
                Err(e) => (PlaybackStatus::Failed(e.to_string()), None),
            }
        }
    };
    Ok(LoginOutcome {
        secrets: Secrets { web_refresh: api.refresh_token(), playback: credentials },
        account,
        playback,
    })
}

/// Result of the unofficial sign-in: playback only.
#[derive(Debug, Clone)]
pub struct PlaybackOutcome {
    /// librespot credentials (absent for a free account).
    pub credentials: Option<PlaybackCredentials>,
    pub playback: PlaybackStatus,
}

/// Unofficial sign-in: librespot alone, without Client ID or Web API. A page
/// opens in the browser. Blocking: run in the background; `cancel` interrupts the wait.
///
/// librespot stops the whole process for a free account: the sign-in therefore
/// happens in a subprocess ([`LOGIN_ARG`], [`run_login_child`]).
pub fn login_playback(cancel: &AtomicBool) -> Result<PlaybackOutcome> {
    isolated::login(cancel)
}

/// Sign-in modes, the official one first.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::OAuthPkce, "auth-spotify-app"),
    AuthMode::unofficial(AuthKind::OAuthPkce, "auth-spotify-librespot"),
];

/// Configuration of a connected account.
pub struct Config {
    /// User's application Client ID; empty in unofficial mode.
    pub client_id: String,
    pub secrets: Secrets,
    /// Called when Spotify replaces the refresh token.
    pub on_refresh: Option<OnRefreshToken>,
}

impl std::fmt::Debug for Config {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub struct Spotify {
    web: Option<WebApi>,
    streamer: Option<playback::Streamer>,
    playback: Mutex<PlaybackStatus>,
    /// Kept so that open streams survive the provider.
    _rt: Option<Arc<Runtime>>,
}

impl Spotify {
    /// Without an account: only public metadata ([`public`]) is used.
    pub fn disconnected() -> Self {
        Self {
            web: None,
            streamer: None,
            playback: Mutex::new(PlaybackStatus::Unavailable),
            _rt: None,
        }
    }

    pub fn new(config: Option<Config>) -> Self {
        // Official sign-in (Web API) and/or playback only (unofficial).
        let Some(config) =
            config.filter(|c| !c.secrets.web_refresh.is_empty() || c.secrets.playback.is_some())
        else {
            return Self::disconnected();
        };
        let web =
            (!config.secrets.web_refresh.is_empty() && !config.client_id.is_empty()).then(|| {
                WebApi::from_refresh_token(
                    config.client_id.clone(),
                    config.secrets.web_refresh.clone(),
                    config.on_refresh.clone(),
                )
            });
        let rt = config.secrets.playback.as_ref().and_then(|_| playback::runtime().ok());
        let streamer = rt
            .clone()
            .zip(config.secrets.playback.as_ref())
            .and_then(|(rt, creds)| playback::Streamer::new(rt, creds));
        let status =
            if streamer.is_some() { PlaybackStatus::Ready } else { PlaybackStatus::Unavailable };
        Self { web, streamer, playback: Mutex::new(status), _rt: rt }
    }

    /// Account connected to the Web API (official sign-in).
    pub fn is_connected(&self) -> bool {
        self.web.is_some()
    }

    /// A playback session is registered (official or unofficial sign-in).
    pub fn has_playback(&self) -> bool {
        self.streamer.is_some()
    }

    pub fn playback_status(&self) -> PlaybackStatus {
        self.playback.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set_playback(
        &self,
        status: PlaybackStatus,
    ) {
        *self.playback.lock().unwrap_or_else(|e| e.into_inner()) = status;
    }

    /// Is direct playback possible (otherwise: cross-service fallback)?
    pub fn can_stream(&self) -> bool {
        self.streamer.is_some() && self.playback_status() == PlaybackStatus::Ready
    }

    fn web(&self) -> Result<&WebApi> {
        self.web.as_ref().ok_or(Error::NotAuthenticated)
    }

    /// Account (blocking; cached).
    pub fn account(&self) -> Result<Account> {
        self.web()?.account()
    }

    pub fn cached_account(&self) -> Option<Account> {
        self.web.as_ref().and_then(WebApi::cached_account)
    }

    /// Opens the playback session and checks the subscription (blocking).
    pub fn warm_up(&self) {
        if let Some(s) = &self.streamer {
            match s.warm_up() {
                Ok(Some(false)) | Err(Error::PremiumRequired) => {
                    self.set_playback(PlaybackStatus::PremiumRequired)
                }
                Ok(_) => self.set_playback(PlaybackStatus::Ready),
                Err(e) => self.set_playback(PlaybackStatus::Failed(e.to_string())),
            }
        }
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        self.web()?.playlists()
    }

    pub fn playlist(
        &self,
        id: &str,
    ) -> Result<PlaylistPage> {
        self.web()?.playlist(id)
    }

    pub fn liked(&self) -> Result<Vec<Track>> {
        self.web()?.liked()
    }

    pub fn search_tracks(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Track>> {
        self.web()?.search_tracks(query, limit)
    }

    pub fn track(
        &self,
        id: &str,
    ) -> Result<Track> {
        self.web()?.track(id)
    }

    /// Audio stream of a track, via librespot (blocking).
    pub fn stream(
        &self,
        id: &str,
    ) -> Result<AudioSource> {
        let streamer = self.streamer.as_ref().ok_or(Error::PremiumRequired)?;
        match streamer.open(id) {
            Ok(s) => Ok(AudioSource::Media {
                reader: s.reader,
                len: s.len,
                container: Some(s.container.to_owned()),
            }),
            Err(Error::PremiumRequired) => {
                self.set_playback(PlaybackStatus::PremiumRequired);
                Err(Error::PremiumRequired)
            }
            Err(e) => Err(e),
        }
    }
}

#[async_trait]
impl Provider for Spotify {
    fn id(&self) -> ProviderId {
        ID
    }

    fn auth_modes(&self) -> &'static [AuthMode] {
        AUTH_MODES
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

    async fn search(
        &self,
        query: &str,
        kind: Kind,
    ) -> Result<Vec<Item>> {
        if kind != Kind::Track {
            return Err(Error::Unsupported("Spotify search: tracks only"));
        }
        Ok(self
            .search_tracks(query, 10)?
            .into_iter()
            .map(|t| Item::Track { track: t.track_ref(), meta: t.meta() })
            .collect())
    }

    async fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<TrackMeta> {
        // Without the Web API (unofficial sign-in): public metadata of the track.
        match self.track(&track.id) {
            Err(Error::NotAuthenticated) => public::track(&track.id),
            other => Ok(other?.meta()),
        }
    }

    async fn open_stream(
        &self,
        track: &TrackRef,
    ) -> Result<AudioSource> {
        self.stream(&track.id)
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Ok(self
            .playlists()?
            .into_iter()
            .map(|p| PlaylistRef {
                provider: ID,
                id: p.id,
                title: p.title,
                track_count: p.track_count,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_by_default() {
        let s = Spotify::new(None);
        assert!(!s.is_connected());
        assert!(!s.can_stream());
        assert!(matches!(s.playlists(), Err(Error::NotAuthenticated)));
        assert!(matches!(s.stream("x"), Err(Error::PremiumRequired)));
        assert_eq!(redirect_uri(), "http://127.0.0.1:8899/callback");
    }

    #[test]
    fn playback_only_connection_is_not_a_web_account() {
        // Unofficial sign-in: librespot playback, without Client ID.
        let s = Spotify::new(Some(Config {
            client_id: String::new(),
            secrets: Secrets {
                web_refresh: String::new(),
                playback: Some(PlaybackCredentials("{}".into())),
            },
            on_refresh: None,
        }));
        assert!(!s.is_connected(), "no Web API");
        assert!(matches!(s.playlists(), Err(Error::NotAuthenticated)));
        assert!(AUTH_MODES.first().is_some_and(|m| m.official));
        assert!(AUTH_MODES.iter().any(|m| !m.official));
    }

    #[test]
    fn nothing_saved_means_disconnected() {
        let s = Spotify::new(Some(Config {
            client_id: String::new(),
            secrets: Secrets { web_refresh: String::new(), playback: None },
            on_refresh: None,
        }));
        assert!(!s.is_connected() && !s.has_playback());
    }

    #[test]
    fn web_only_account_cannot_stream() {
        let s = Spotify::new(Some(Config {
            client_id: "cid".into(),
            secrets: Secrets { web_refresh: "r".into(), playback: None },
            on_refresh: None,
        }));
        assert!(s.is_connected());
        assert!(!s.can_stream());
        assert_eq!(s.playback_status(), PlaybackStatus::Unavailable);
    }
}
