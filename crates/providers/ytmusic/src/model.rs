//! Ce que l'on retient des réponses de YouTube Music.

use mixtape_provider::{ProviderId, TrackMeta, TrackRef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistRef {
    /// `browseId` de la page de l'artiste, quand le service la donne.
    pub id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
}

/// Une piste (« song » ou vidéo musicale).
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
        self.artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistSummary {
    pub id: String,
    pub name: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSummary {
    /// Identifiant de la playlist, sans le préfixe `VL`.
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

/// Album ou playlist.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AlbumPage {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub thumbnail: Option<String>,
    pub tracks: Vec<Song>,
}

/// Résultats d'une recherche, par type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchResults {
    pub songs: Vec<Song>,
    pub albums: Vec<AlbumSummary>,
    pub artists: Vec<ArtistSummary>,
}

/// Bibliothèque du compte connecté.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Library {
    pub liked: Vec<Song>,
    pub playlists: Vec<PlaylistSummary>,
}
