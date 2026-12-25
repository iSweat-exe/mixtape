//! What we keep from YouTube Music's responses.

use mixtape_provider::{ProviderId, TrackMeta, TrackRef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistRef {
    /// `browseId` of the artist's page, when the service gives it.
    pub id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
}

/// A track ("song" or music video).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_ms: Option<u32>,
    pub thumbnail: Option<String>,
}

impl Song {
    pub fn artist(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    pub fn track_ref(&self) -> TrackRef {
        TrackRef {
            provider: ProviderId::YtMusic,
            id: self.video_id.clone(),
            isrc: None,
            title: Some(self.title.clone()),
            artist: Some(self.artist()),
            duration_ms: self.duration_ms,
            artwork_url: self.thumbnail.clone(),
        }
    }

    pub fn meta(&self) -> TrackMeta {
        TrackMeta {
            title: self.title.clone(),
            artists: self.artists.iter().map(|a| a.name.clone()).collect(),
            album: self.album.as_ref().map(|a| a.title.clone()),
            duration_ms: self.duration_ms,
            isrc: None,
            artwork_url: self.thumbnail.clone(),
        }
    }
}

/// What kind of release an album search result is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReleaseKind {
    #[default]
    Album,
    Single,
    Ep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub thumbnail: Option<String>,
    /// Album, single or EP (an album when the page does not say, as on an artist page).
    pub kind: ReleaseKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistSummary {
    pub id: String,
    pub name: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSummary {
    /// Playlist ID, without the `VL` prefix.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArtistPage {
    pub id: String,
    pub name: String,
    pub thumbnail: Option<String>,
    pub songs: Vec<Song>,
    pub albums: Vec<AlbumSummary>,
}

/// Album or playlist.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AlbumPage {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub thumbnail: Option<String>,
    pub tracks: Vec<Song>,
}

/// Episodes of a podcast, the latest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Episodes {
    pub episodes: Vec<Song>,
    /// Token of the older ones, if there are any.
    pub next: Option<String>,
}

/// A show. Its episodes are ordinary tracks, whose artist is the show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PodcastPage {
    pub id: String,
    pub title: String,
    pub author: String,
    pub thumbnail: Option<String>,
    pub latest: Episodes,
}

/// Search results, by type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchResults {
    pub songs: Vec<Song>,
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
}

/// Library of the signed-in account.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Library {
    pub liked: Vec<Song>,
    pub playlists: Vec<PlaylistSummary>,
}

/// One page of the home recommendations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HomePage {
    pub shelves: Vec<HomeShelf>,
    /// Token of the following page, if there is one.
    pub next: Option<String>,
}

/// A row of the YouTube Music home page ("Quick picks", "Mixed for you"...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeShelf {
    /// Title given by the service.
    pub title: String,
    pub items: Vec<HomeItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeItem {
    Song(Song),
    /// Album or playlist.
    Collection(PlaylistSummary),
    Artist(ArtistSummary),
}
