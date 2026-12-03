//! Track references: the only thing that travels between friends.

use std::fmt;
use std::str::FromStr;

/// Audio service a track comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProviderId {
    Spotify,
    YtMusic,
    SoundCloud,
    // Planned services: the code knows them (track references, settings, fallback)
    // but their playback is not wired up yet. See `PLANNED` and
    // `docs/providers-futurs.md`.
    AppleMusic,
    Deezer,
    Tidal,
    /// File on the user's computer. Never shared with friends: its identifier is a
    /// local path.
    Local,
}

impl ProviderId {
    pub const ALL: [ProviderId; 7] = [
        Self::Spotify,
        Self::YtMusic,
        Self::SoundCloud,
        Self::AppleMusic,
        Self::Deezer,
        Self::Tidal,
        Self::Local,
    ];

    /// Streaming services, without local files.
    pub const SERVICES: [ProviderId; 6] = [
        Self::Spotify,
        Self::YtMusic,
        Self::SoundCloud,
        Self::AppleMusic,
        Self::Deezer,
        Self::Tidal,
    ];

    /// Planned services, not playable yet: no login and no playback. Their tracks
    /// (coming from a friend) go through the fallback to a playable service.
    pub const PLANNED: [ProviderId; 3] = [Self::AppleMusic, Self::Deezer, Self::Tidal];

    /// True if the service is planned but not yet integrated.
    pub const fn is_planned(self) -> bool {
        matches!(self, Self::AppleMusic | Self::Deezer | Self::Tidal)
    }

    /// True if a track from this source can travel in a shared playlist.
    pub const fn is_shareable(self) -> bool {
        !matches!(self, Self::Local)
    }

    /// Stable identifier, used in shared documents.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::YtMusic => "ytmusic",
            Self::SoundCloud => "soundcloud",
            Self::AppleMusic => "applemusic",
            Self::Deezer => "deezer",
            Self::Tidal => "tidal",
            Self::Local => "local",
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseProviderIdError(pub String);

impl fmt::Display for ParseProviderIdError {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "unknown provider: {:?}", self.0)
    }
}

impl std::error::Error for ParseProviderIdError {}

impl FromStr for ProviderId {
    type Err = ParseProviderIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| ParseProviderIdError(s.to_owned()))
    }
}

/// Reference to a track on a service: `{ provider, id }`, plus metadata copied when
/// known (for display and fallback).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrackRef {
    pub provider: ProviderId,
    pub id: String,
    pub isrc: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration_ms: Option<u32>,
    /// Cover art, when the service provides it: travels with the track (shared
    /// playlists, listening together) so peers display it too.
    pub artwork_url: Option<String>,
}

impl TrackRef {
    pub fn new(
        provider: ProviderId,
        id: impl Into<String>,
    ) -> Self {
        Self {
            provider,
            id: id.into(),
            isrc: None,
            title: None,
            artist: None,
            duration_ms: None,
            artwork_url: None,
        }
    }

    /// Two references point to the same track if service and id are equal, whatever
    /// metadata was copied.
    pub fn same_track(
        &self,
        other: &TrackRef,
    ) -> bool {
        self.provider == other.provider && self.id == other.id
    }
}

impl fmt::Display for TrackRef {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{}:{}", self.provider, self.id)
    }
}

/// Full metadata of a track, obtained from the service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackMeta {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u32>,
    pub isrc: Option<String>,
    pub artwork_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_id_round_trip() {
        for p in ProviderId::ALL {
            assert_eq!(p.as_str().parse::<ProviderId>(), Ok(p));
        }
        assert!("napster".parse::<ProviderId>().is_err());
    }

    #[test]
    fn planned_services_are_known_but_not_integrated() {
        for p in ProviderId::PLANNED {
            assert!(p.is_planned() && p.is_shareable());
            assert!(ProviderId::SERVICES.contains(&p));
        }
        assert!(!ProviderId::SoundCloud.is_planned() && !ProviderId::Local.is_planned());
        assert_eq!("tidal".parse(), Ok(ProviderId::Tidal));
    }

    #[test]
    fn same_track_ignores_metadata() {
        let a = TrackRef::new(ProviderId::Spotify, "xyz");
        let mut b = a.clone();
        b.title = Some("Title".into());
        assert!(a.same_track(&b));
        assert_ne!(a, b);
        assert_eq!(a.to_string(), "spotify:xyz");
    }
}
