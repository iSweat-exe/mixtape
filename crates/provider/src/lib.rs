//! Common contract for audio services.
//!
//! Each service lives in its own crate (`mixtape-provider-spotify`, `mixtape-provider-ytmusic`,
//! `mixtape-provider-soundcloud`) and implements [`Provider`]: a breaking change on a service's
//! side only touches one module.

pub mod import;
pub mod matching;

use std::fmt;
use std::io::{Read, Seek};

use async_trait::async_trait;
pub use mixtape_core::{ProviderId, TrackMeta, TrackRef};

/// HTTP client for the services: global timeout, and error statuses returned
/// as responses (each service translates them itself).
pub fn http_agent(timeout: std::time::Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .into()
}

/// URL parameter encoding (RFC 3986: only unreserved characters are left as-is).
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

/// Start of the message of [`Error::ToolMissing`].
pub const TOOL_MISSING_PREFIX: &str = "required tool: ";

/// Name of the missing tool, if this message comes from [`Error::ToolMissing`].
pub fn missing_tool(message: &str) -> Option<&str> {
    message.strip_prefix(TOOL_MISSING_PREFIX)
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sign-in to the service required")]
    NotAuthenticated,
    #[error("a premium subscription is required")]
    PremiumRequired,
    #[error("not found: {0}")]
    NotFound(String),
    /// An optional external tool is missing (`yt-dlp`): the app offers to install it.
    /// The text starts with [`TOOL_MISSING_PREFIX`], so the UI recognizes it even
    /// when passed as a string.
    #[error("required tool: {0}")]
    ToolMissing(&'static str),
    #[error("not supported by this provider: {0}")]
    Unsupported(&'static str),
    #[error("network error: {0}")]
    Network(String),
    #[error("{0}")]
    Other(String),
}

/// Kind of result to search for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Track,
    Album,
    Artist,
    Playlist,
}

/// Reference to a playlist hosted by a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistRef {
    pub provider: ProviderId,
    pub id: String,
    pub title: String,
    pub track_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Track { track: TrackRef, meta: TrackMeta },
    Playlist(PlaylistRef),
    Album { provider: ProviderId, id: String, title: String, artist: String },
    Artist { provider: ProviderId, id: String, name: String },
}

/// What a provider can do, used to adapt the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub requires_premium: bool,
    pub requires_login_for_search: bool,
    pub seek: bool,
    pub gapless: bool,
    /// Search by ISRC is possible (useful for the cross-service fallback).
    pub isrc_search: bool,
}

/// Audio source returned by a provider, to be decoded by `mixtape-audio`.
pub enum AudioSource {
    /// Decodable HTTP(S) stream (progressive MP3...).
    Http { url: String, headers: Vec<(String, String)> },
    /// HLS playlist whose segments are concatenated end to end.
    Hls {
        url: String,
        headers: Vec<(String, String)>,
        /// Extension of the segment content (`mp3`, `m4a`), used for detection.
        container: Option<String>,
    },
    /// Already-open byte stream in a decodable format.
    Reader(Box<dyn Read + Send + Sync>),
    /// Already-open seekable stream (file decrypted on the fly...) of known length:
    /// seeking within the track works.
    Media {
        reader: Box<dyn ReadSeek>,
        len: u64,
        /// Format extension (`ogg`, `mp3`), used for detection.
        container: Option<String>,
    },
}

/// Seekable reader, for [`AudioSource::Media`].
pub trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

impl fmt::Debug for AudioSource {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            // Headers can contain tokens: only their count is shown.
            Self::Http { url, headers } => f
                .debug_struct("Http")
                .field("url", url)
                .field("headers", &headers.len())
                .finish(),
            Self::Hls { url, container, .. } => {
                f.debug_struct("Hls").field("url", url).field("container", container).finish()
            }
            Self::Reader(_) => f.write_str("Reader(..)"),
            Self::Media { len, container, .. } => f
                .debug_struct("Media")
                .field("len", len)
                .field("container", container)
                .finish_non_exhaustive(),
        }
    }
}

/// How to sign in to a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthKind {
    /// No sign-in (open service).
    None,
    /// API key that the user creates on the service themselves.
    ApiKey,
    /// Classic OAuth 2 (authorization code) with the client ID and secret of an
    /// application that the user creates on the service.
    OAuthCode,
    /// OAuth 2 with PKCE: browser, then redirect to a local address.
    OAuthPkce,
    /// OAuth device-code flow: the user enters a code on the service's website.
    DeviceCode,
    /// Cookies from a web session opened in a sign-in window (as with YouTube Music).
    WebviewCookies,
    /// Public client ID of the service's web client (like SoundCloud's `client_id`).
    WebClientId,
    /// Server address and account (Subsonic, Jellyfin...).
    ServerLogin,
    /// Developer token that the user signs with their own private key (Apple Music).
    DeveloperToken,
}

/// One sign-in mode offered by a service.
///
/// Each service declares one or two, the official one first; the Accounts page uses
/// them to offer the choice and to flag unofficial modes, without service-specific code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AuthMode {
    pub kind: AuthKind,
    /// `false`: flagged as "unofficial" (may stop working, service terms).
    pub official: bool,
    /// Key of the explanation sentence in the language files.
    pub label_key: &'static str,
}

impl AuthMode {
    pub const fn official(
        kind: AuthKind,
        label_key: &'static str,
    ) -> Self {
        Self { kind, official: true, label_key }
    }

    pub const fn unofficial(
        kind: AuthKind,
        label_key: &'static str,
    ) -> Self {
        Self { kind, official: false, label_key }
    }
}

/// Integration status of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Maturity {
    /// Search, playback (direct or through an equivalent) and any sign-in work.
    Ready,
    /// Skeleton: types, sign-in modes and entry points are in place, but not the
    /// communication with the service.
    Planned,
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn capabilities(&self) -> Capabilities;
    /// Sign-in modes, the official one first. Empty: no sign-in.
    fn auth_modes(&self) -> &'static [AuthMode] {
        &[]
    }
    /// Integration status (default: ready).
    fn maturity(&self) -> Maturity {
        Maturity::Ready
    }
    async fn search(
        &self,
        query: &str,
        kind: Kind,
    ) -> Result<Vec<Item>>;
    /// Tracks from a wider search (videos, unfiltered results), used when looking for the
    /// equivalent of a track and [`Self::search`] found nothing sure. Empty by default.
    async fn search_wide(
        &self,
        _query: &str,
    ) -> Result<Vec<Item>> {
        Ok(Vec::new())
    }
    async fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<TrackMeta>;
    async fn open_stream(
        &self,
        track: &TrackRef,
    ) -> Result<AudioSource>;
    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>>;
}
