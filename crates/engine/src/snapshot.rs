//! What a front end displays. Plain data, serializable.

use mixtape_core::{ProviderId, TrackRef};
use serde::{Deserialize, Serialize};

/// A track as the front end sees it, and sends it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDto {
    pub provider: String,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<u32>,
    pub artwork_url: Option<String>,
    pub isrc: Option<String>,
}

pub fn provider_from_str(name: &str) -> Option<ProviderId> {
    ProviderId::ALL.into_iter().find(|p| p.as_str() == name)
}

impl From<&TrackRef> for TrackDto {
    fn from(t: &TrackRef) -> Self {
        Self {
            provider: t.provider.as_str().to_owned(),
            id: t.id.clone(),
            title: t.title.clone().unwrap_or_default(),
            artist: t.artist.clone().unwrap_or_default(),
            duration_ms: t.duration_ms,
            artwork_url: t.artwork_url.clone(),
            isrc: t.isrc.clone(),
        }
    }
}

impl TrackDto {
    /// `None` for a service this version does not know.
    pub fn to_ref(&self) -> Option<TrackRef> {
        let provider = provider_from_str(&self.provider)?;
        Some(TrackRef {
            isrc: self.isrc.clone(),
            title: Some(self.title.clone()),
            artist: Some(self.artist.clone()),
            duration_ms: self.duration_ms,
            artwork_url: self.artwork_url.clone(),
            ..TrackRef::new(provider, self.id.clone())
        })
    }
}

/// A look-alike the user may accept.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    pub track: TrackDto,
    /// From 0 to 100.
    pub score: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// In displayed order.
    pub queue: Vec<TrackDto>,
    pub current: Option<usize>,
    pub loading: bool,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    /// From 0 to 1.
    pub volume: f32,
    pub shuffle: bool,
    /// `off`, `all` or `one`.
    pub repeat: &'static str,
    /// Service actually playing, when it is not the track's own.
    pub via: Option<String>,
    pub error: Option<String>,
    pub choices: Vec<Choice>,
}
