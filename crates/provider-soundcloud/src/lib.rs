//! SoundCloud provider.
//!
//! Two ways to sign in, chosen by the user in the settings:
//!
//! - **Official API**: the user provides their own SoundCloud application (ID and
//!   secret, Artist Pro account). A token is obtained via the `client_credentials` flow
//!   and `api.soundcloud.com` is called.
//! - **Entered client_id**: the user pastes a `client_id` they provide themselves; the
//!   API v2 used by the website (`api-v2.soundcloud.com`) is called. This mode is
//!   unofficial and is flagged as such in the settings.
//!
//! The provider does not extract any credential on its own: without settings, it
//! answers `Error::NotAuthenticated`.

mod api;
mod model;
mod util;

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, Capabilities, Error, Item, Kind, PlaylistRef, Provider, ProviderId, Result,
    TrackMeta, TrackRef,
};

pub use api::Endpoints;
pub use model::{StreamChoice, Track, Transcoding};

pub const ID: ProviderId = ProviderId::SoundCloud;

/// Credentials provided by the user.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// The user's SoundCloud application (official API).
    Official { client_id: String, client_secret: String },
    /// `client_id` entered by the user, for the website's API v2 (unofficial).
    WebClientId(String),
}

impl std::fmt::Debug for Credentials {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        // Never log secrets.
        match self {
            Self::Official { client_id, .. } => {
                f.debug_struct("Official").field("client_id", client_id).finish_non_exhaustive()
            }
            Self::WebClientId(_) => f.write_str("WebClientId(..)"),
        }
    }
}

#[derive(Debug)]
pub struct SoundCloud {
    credentials: Option<Credentials>,
    endpoints: Endpoints,
    token: Mutex<Option<api::Token>>,
    /// Recently seen tracks (search results), to open the stream without
    /// requesting the track again.
    seen: Mutex<HashMap<u64, Track>>,
}

impl SoundCloud {
    pub fn new(credentials: Option<Credentials>) -> Self {
        Self::with_endpoints(credentials, Endpoints::default())
    }

    /// With other API addresses (tests).
    pub fn with_endpoints(
        credentials: Option<Credentials>,
        endpoints: Endpoints,
    ) -> Self {
        Self {
            credentials,
            endpoints,
            token: Mutex::new(None),
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.credentials.is_some()
    }

    fn credentials(&self) -> Result<&Credentials> {
        self.credentials.as_ref().ok_or(Error::NotAuthenticated)
    }

    /// Authorization header for the official API (token renewed when needed).
    fn bearer(
        &self,
        client_id: &str,
        client_secret: &str,
    ) -> Result<String> {
        let mut token = self.token.lock().unwrap_or_else(|e| e.into_inner());
        if token.as_ref().is_none_or(|t| t.is_expired()) {
            *token = Some(api::fetch_token(&self.endpoints, client_id, client_secret)?);
        }
        Ok(format!("OAuth {}", token.as_ref().map(|t| t.access.as_str()).unwrap_or_default()))
    }

    /// Track search (blocking: call from a background thread).
    pub fn search_tracks(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<Track>> {
        let tracks = match self.credentials()? {
            Credentials::Official { client_id, client_secret } => {
                let auth = self.bearer(client_id, client_secret)?;
                api::official_search(&self.endpoints, &auth, query, limit)?
            }
            Credentials::WebClientId(client_id) => {
                api::v2_search(&self.endpoints, client_id, query, limit)?
            }
        };
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        for t in &tracks {
            seen.insert(t.id, t.clone());
        }
        Ok(tracks)
    }

    fn track(
        &self,
        id: u64,
    ) -> Result<Track> {
        if let Some(t) = self.seen.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
            return Ok(t.clone());
        }
        let track = match self.credentials()? {
            Credentials::Official { client_id, client_secret } => {
                let auth = self.bearer(client_id, client_secret)?;
                api::official_track(&self.endpoints, &auth, id)?
            }
            Credentials::WebClientId(client_id) => api::v2_track(&self.endpoints, client_id, id)?,
        };
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).insert(id, track.clone());
        Ok(track)
    }

    /// Avatar of the account that published the track, at 500×500 (blocking).
    /// `None` for SoundCloud's default avatar.
    pub fn uploader_avatar(
        &self,
        id: u64,
    ) -> Result<Option<String>> {
        Ok(self
            .track(id)?
            .user
            .and_then(|u| u.avatar_url)
            .filter(|u| !u.contains("default_avatar"))
            .map(|u| u.replace("-large.", "-t500x500.")))
    }

    /// Audio source of a track (blocking).
    pub fn stream(
        &self,
        id: u64,
    ) -> Result<AudioSource> {
        match self.credentials()? {
            Credentials::Official { client_id, client_secret } => {
                let auth = self.bearer(client_id, client_secret)?;
                api::official_stream(&self.endpoints, &auth, id)
            }
            Credentials::WebClientId(client_id) => {
                let track = self.track(id)?;
                let candidates = track.stream_candidates();
                if candidates.is_empty() {
                    return Err(Error::Unsupported(
                        if track
                            .media
                            .transcodings
                            .iter()
                            .any(|t| t.format.protocol.contains("encrypted"))
                        {
                            "encrypted stream (DRM): SoundCloud offers no playable version of this track"
                        } else {
                            "no playable stream for this track"
                        },
                    ));
                }
                // Each version is tried in turn: SoundCloud sometimes removes one (404)
                // while another still answers.
                let mut failures = Vec::new();
                for choice in &candidates {
                    match api::v2_stream(client_id, &track, choice) {
                        Ok(source) => return Ok(source),
                        Err(Error::NotAuthenticated) => return Err(Error::NotAuthenticated),
                        Err(e) => failures.push(format!("{}: {}", choice.label, short(&e))),
                    }
                }
                Err(Error::Other(format!("no stream version responded ({})", failures.join("; "))))
            }
        }
    }
}

/// Short error, without address (which contains the client_id).
fn short(e: &Error) -> String {
    match e {
        Error::NotFound(_) => "not found".into(),
        other => other.to_string(),
    }
}

fn parse_id(track: &TrackRef) -> Result<u64> {
    if track.provider != ID {
        return Err(Error::NotFound(track.to_string()));
    }
    track.id.parse().map_err(|_| Error::NotFound(track.to_string()))
}

#[async_trait]
impl Provider for SoundCloud {
    fn id(&self) -> ProviderId {
        ID
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            requires_premium: false,
            requires_login_for_search: true,
            seek: true,
            gapless: false,
            isrc_search: false,
        }
    }

    async fn search(
        &self,
        query: &str,
        kind: Kind,
    ) -> Result<Vec<Item>> {
        if kind != Kind::Track {
            return Err(Error::Unsupported("SoundCloud: only track search is supported"));
        }
        Ok(self
            .search_tracks(query, 30)?
            .into_iter()
            .map(|t| Item::Track { track: t.track_ref(), meta: t.meta() })
            .collect())
    }

    async fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<TrackMeta> {
        Ok(self.track(parse_id(track)?)?.meta())
    }

    async fn open_stream(
        &self,
        track: &TrackRef,
    ) -> Result<AudioSource> {
        self.stream(parse_id(track)?)
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Err(Error::Unsupported("SoundCloud playlists: planned for later"))
    }
}
