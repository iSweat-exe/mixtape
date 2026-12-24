//! Deezer provider: search and track metadata through the public API.
//!
//! No account and no key: <https://api.deezer.com> answers catalog requests without
//! sign-in. Deezer's full streams are encrypted and are not read here: a Deezer track is
//! played through its equivalent on a playable service (see
//! `mixtape_provider::matching`), like any track whose service cannot stream it.
//!
//! The HTTP calls are blocking ([`Deezer::search_tracks`], [`Deezer::track`]): run them
//! on a background thread.

use std::time::Duration;

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, Capabilities, Error, Item, Kind, Maturity, PlaylistRef, Provider, ProviderId,
    Result, TrackMeta, TrackRef, http_agent, percent_encode,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;

pub const ID: ProviderId = ProviderId::Deezer;

/// Public API address.
pub const API_BASE: &str = "https://api.deezer.com";

const TIMEOUT: Duration = Duration::from_secs(20);

const NO_STREAM: &str = "Deezer: streams are not read, the track plays through an equivalent";

/// A track as the public API describes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Track {
    pub id: u64,
    pub title: String,
    /// In seconds.
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub isrc: Option<String>,
    pub artist: Artist,
    #[serde(default)]
    pub album: Option<Album>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Artist {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Album {
    pub title: String,
    #[serde(default)]
    pub cover_big: Option<String>,
    #[serde(default)]
    pub cover_medium: Option<String>,
}

impl Track {
    pub fn duration_ms(&self) -> u64 {
        self.duration.saturating_mul(1000)
    }

    pub fn album_title(&self) -> Option<String> {
        self.album.as_ref().map(|a| a.title.clone())
    }

    /// Cover address, the largest one given.
    pub fn artwork(&self) -> Option<String> {
        let album = self.album.as_ref()?;
        [&album.cover_big, &album.cover_medium]
            .into_iter()
            .flatten()
            .find(|u| !u.is_empty())
            .cloned()
    }

    pub fn meta(&self) -> TrackMeta {
        TrackMeta {
            title: self.title.clone(),
            artists: vec![self.artist.name.clone()],
            album: self.album_title(),
            duration_ms: u32::try_from(self.duration_ms()).ok().filter(|d| *d > 0),
            isrc: self.isrc.clone().filter(|i| !i.is_empty()),
            artwork_url: self.artwork(),
        }
    }

    pub fn track_ref(&self) -> TrackRef {
        let meta = self.meta();
        TrackRef {
            provider: ID,
            id: self.id.to_string(),
            isrc: meta.isrc,
            title: Some(meta.title),
            artist: Some(self.artist.name.clone()),
            duration_ms: meta.duration_ms,
            artwork_url: meta.artwork_url,
        }
    }
}

#[derive(Deserialize)]
struct Page {
    data: Vec<Track>,
}

/// The API reports its errors in the body, with a success status.
#[derive(Deserialize)]
struct Failure {
    error: ApiError,
}

#[derive(Deserialize)]
struct ApiError {
    #[serde(default)]
    message: String,
    #[serde(default)]
    code: i64,
}

/// "No data" error code of the API.
const CODE_NO_DATA: i64 = 800;

fn decode<T: DeserializeOwned>(body: &str) -> Result<T> {
    if let Ok(Failure { error }) = serde_json::from_str::<Failure>(body) {
        return Err(if error.code == CODE_NO_DATA {
            Error::NotFound(error.message)
        } else {
            Error::Other(format!("Deezer: {}", error.message))
        });
    }
    serde_json::from_str(body).map_err(|e| Error::Other(format!("Deezer: unreadable reply: {e}")))
}

fn get<T: DeserializeOwned>(path: &str) -> Result<T> {
    let mut response = http_agent(TIMEOUT)
        .get(format!("{API_BASE}{path}"))
        .call()
        .map_err(|e| Error::Network(e.to_string()))?;
    if !response.status().is_success() {
        return Err(Error::Network(format!("Deezer: HTTP {}", response.status().as_u16())));
    }
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    decode(&body)
}

#[derive(Debug, Default)]
pub struct Deezer;

impl Deezer {
    pub fn new() -> Self {
        Self
    }

    /// Tracks matching `query`. Blocking.
    pub fn search_tracks(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Track>> {
        let page: Page = get(&format!("/search?q={}&limit={limit}", percent_encode(query)))?;
        Ok(page.data)
    }

    /// The record of one track. Blocking.
    pub fn track(
        &self,
        id: &str,
    ) -> Result<Track> {
        // Digits only: the identifier may come from a friend and goes into the address.
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::NotFound(format!("Deezer track {id}")));
        }
        get(&format!("/track/{id}"))
    }
}

#[async_trait]
impl Provider for Deezer {
    fn id(&self) -> ProviderId {
        ID
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            requires_premium: false,
            requires_login_for_search: false,
            seek: true,
            gapless: false,
            isrc_search: false,
        }
    }

    fn maturity(&self) -> Maturity {
        Maturity::Ready
    }

    async fn search(
        &self,
        query: &str,
        kind: Kind,
    ) -> Result<Vec<Item>> {
        if kind != Kind::Track {
            return Err(Error::Unsupported("Deezer: only tracks can be searched"));
        }
        Ok(self
            .search_tracks(query, 30)?
            .iter()
            .map(|t| Item::Track { track: t.track_ref(), meta: t.meta() })
            .collect())
    }

    async fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<TrackMeta> {
        Ok(self.track(&track.id)?.meta())
    }

    async fn open_stream(
        &self,
        _track: &TrackRef,
    ) -> Result<AudioSource> {
        Err(Error::Unsupported(NO_STREAM))
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Err(Error::Unsupported("Deezer: playlists need an account"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;

    const SEARCH: &str = r#"{"data":[{"id":3135556,"title":"Harder, Better","duration":224,
        "artist":{"id":27,"name":"Daft Punk"},
        "album":{"id":302127,"title":"Discovery","cover_medium":"m.jpg","cover_big":"b.jpg"}},
        {"id":1,"title":"Bare","artist":{"name":"Nobody"}}],"total":2}"#;

    #[test]
    fn reads_a_search_page() {
        let page: Page = decode(SEARCH).unwrap();
        let full = &page.data[0];
        assert_eq!(full.duration_ms(), 224_000);
        assert_eq!(full.artwork().as_deref(), Some("b.jpg"));
        let r = full.track_ref();
        assert_eq!((r.provider, r.id.as_str()), (ProviderId::Deezer, "3135556"));
        assert_eq!(r.artist.as_deref(), Some("Daft Punk"));
        let bare = page.data[1].meta();
        assert_eq!((bare.duration_ms, bare.album, bare.artwork_url), (None, None, None));
    }

    #[test]
    fn errors_in_the_body_are_errors() {
        let missing = r#"{"error":{"type":"DataException","message":"no data","code":800}}"#;
        assert!(matches!(decode::<Track>(missing), Err(Error::NotFound(_))));
        let quota = r#"{"error":{"type":"Exception","message":"Quota limit exceeded","code":4}}"#;
        assert!(matches!(decode::<Page>(quota), Err(Error::Other(_))));
        assert!(decode::<Page>("<html>").is_err());
    }

    #[test]
    fn only_numeric_identifiers_reach_the_address() {
        for id in ["", "1/../2", "12?x=1", "abc"] {
            assert!(matches!(Deezer::new().track(id), Err(Error::NotFound(_))), "{id}");
        }
    }

    #[test]
    fn streams_are_left_to_the_fallback() {
        let track = TrackRef::new(ID, "1");
        let p = Deezer::new();
        assert!(matches!(block_on(p.open_stream(&track)), Err(Error::Unsupported(_))));
        assert!(p.auth_modes().is_empty());
        assert!(!ProviderId::Deezer.is_planned());
    }
}
