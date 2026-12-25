//! Pages of YouTube Music (home, search, artist, album) and lyrics, as plain data.

use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider_ytmusic::parse::is_podcast;
use mixtape_provider_ytmusic::{
    AlbumSummary, ArtistSummary, Episodes, HomeItem, HomePage, PlaylistSummary, Song,
};
use mixtape_userdata::podcasts::Show;
use serde::Serialize;

use crate::services::song_ref;
use crate::{Services, TrackDto};

/// Something that opens a page: an album, a playlist, an artist or a podcast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tile {
    pub id: String,
    /// `album` (also playlists), `artist` or `podcast`.
    pub kind: &'static str,
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
}

fn album_tile(a: &AlbumSummary) -> Tile {
    let subtitle = match &a.year {
        Some(year) => format!("{} · {year}", a.artist),
        None => a.artist.clone(),
    };
    Tile {
        id: a.id.clone(),
        kind: "album",
        title: a.title.clone(),
        subtitle,
        image: a.thumbnail.clone(),
    }
}

fn artist_tile(a: &ArtistSummary) -> Tile {
    Tile {
        id: a.id.clone(),
        kind: "artist",
        title: a.name.clone(),
        subtitle: String::new(),
        image: a.thumbnail.clone(),
    }
}

fn playlist_tile(p: &PlaylistSummary) -> Tile {
    Tile {
        id: p.id.clone(),
        kind: if is_podcast(&p.id) { "podcast" } else { "album" },
        title: p.title.clone(),
        subtitle: p.subtitle.clone(),
        image: p.thumbnail.clone(),
    }
}

pub(crate) fn show_tile(show: &Show) -> Tile {
    Tile {
        id: show.id.clone(),
        kind: "podcast",
        title: show.title.clone(),
        subtitle: show.author.clone(),
        image: show.image.clone(),
    }
}

fn tracks(songs: &[Song]) -> Vec<TrackDto> {
    songs.iter().map(|s| TrackDto::from(&song_ref(s))).collect()
}

/// A liked track of the account, with the pages it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LikedTrack {
    pub track: TrackDto,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct AccountLibrary {
    pub playlists: Vec<Tile>,
    pub liked: Vec<LikedTrack>,
}

fn liked_track(song: &Song) -> LikedTrack {
    LikedTrack {
        track: TrackDto::from(&song_ref(song)),
        album: song.album.as_ref().map(|a| a.title.clone()),
        album_id: song.album.as_ref().map(|a| a.id.clone()),
        artist_id: song.artists.first().and_then(|a| a.id.clone()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shelf {
    pub title: String,
    pub tracks: Vec<TrackDto>,
    pub tiles: Vec<Tile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shelves {
    pub shelves: Vec<Shelf>,
    /// Token of the following page.
    pub next: Option<String>,
}

fn shelves(page: &HomePage) -> Shelves {
    let shelves = page
        .shelves
        .iter()
        .map(|shelf| {
            let mut out = Shelf {
                title: shelf.title.clone(),
                tracks: Vec::new(),
                tiles: Vec::new(),
            };
            for item in &shelf.items {
                match item {
                    HomeItem::Song(s) => out.tracks.push(TrackDto::from(&song_ref(s))),
                    HomeItem::Collection(p) => out.tiles.push(playlist_tile(p)),
                    HomeItem::Artist(a) => out.tiles.push(artist_tile(a)),
                }
            }
            out
        })
        .collect();
    Shelves { shelves, next: page.next.clone() }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct SearchPage {
    pub tracks: Vec<TrackDto>,
    pub albums: Vec<Tile>,
    pub artists: Vec<Tile>,
    pub podcasts: Vec<Tile>,
    pub episodes: Vec<TrackDto>,
}

/// Episodes of a podcast, the latest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EpisodesDto {
    pub tracks: Vec<TrackDto>,
    /// Token of the older ones.
    pub next: Option<String>,
}

fn episodes(found: Episodes) -> EpisodesDto {
    EpisodesDto { tracks: tracks(&found.episodes), next: found.next }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PodcastDto {
    pub title: String,
    pub author: String,
    pub image: Option<String>,
    #[serde(flatten)]
    pub latest: EpisodesDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
    pub tracks: Vec<TrackDto>,
    pub albums: Vec<Tile>,
}

impl Services {
    pub fn signed_in(&self) -> bool {
        self.ytmusic.is_signed_in()
    }

    /// Playlists and liked tracks of the account; empty when not signed in.
    pub fn account_library(&self) -> Result<AccountLibrary, String> {
        if !self.signed_in() {
            return Ok(AccountLibrary::default());
        }
        let library = self.ytmusic.library().map_err(|e| e.to_string())?;
        Ok(AccountLibrary {
            playlists: library.playlists.iter().map(playlist_tile).collect(),
            liked: library.liked.iter().map(liked_track).collect(),
        })
    }

    /// The artist of exactly this name, with their picture.
    pub fn find_artist(
        &self,
        name: &str,
    ) -> Result<Option<Tile>, String> {
        let find = |name: &str| self.ytmusic.find_artist(name).map_err(|e| e.to_string());
        let mut found = find(name)?;
        // A track by several artists names them all: the first one's page is then shown.
        if found.is_none()
            && let Some((first, _)) = name.split_once(", ")
        {
            found = find(first)?;
        }
        Ok(found.as_ref().map(artist_tile))
    }

    pub fn home(
        &self,
        next: Option<&str>,
    ) -> Result<Shelves, String> {
        let page = match next {
            Some(token) => self.ytmusic.home_more(token),
            None => self.ytmusic.home(),
        };
        page.map(|p| shelves(&p)).map_err(|e| e.to_string())
    }

    pub fn search_page(
        &self,
        provider: ProviderId,
        query: &str,
    ) -> Result<SearchPage, String> {
        if provider != ProviderId::YtMusic {
            let found = crate::Catalog::search(self, provider, query)?;
            let tracks = found.iter().map(TrackDto::from).collect();
            return Ok(SearchPage { tracks, ..SearchPage::default() });
        }
        // Music decides whether the search worked: podcasts only add to it.
        let (found, podcasts, episodes) = std::thread::scope(|s| {
            let podcasts = s.spawn(|| self.ytmusic.search_podcasts(query).unwrap_or_default());
            let episodes = s.spawn(|| self.ytmusic.search_episodes(query).unwrap_or_default());
            let found = self.ytmusic.search_all(query);
            (found, podcasts.join().unwrap_or_default(), episodes.join().unwrap_or_default())
        });
        let found = found.map_err(|e| e.to_string())?;
        Ok(SearchPage {
            tracks: tracks(&found.songs),
            albums: found.albums.iter().map(album_tile).collect(),
            artists: found.artists.iter().map(artist_tile).collect(),
            podcasts: podcasts.iter().map(playlist_tile).collect(),
            episodes: tracks(&episodes),
        })
    }

    pub fn podcast(
        &self,
        id: &str,
    ) -> Result<PodcastDto, String> {
        let page = self.ytmusic.podcast(id).map_err(|e| e.to_string())?;
        Ok(PodcastDto {
            title: page.title,
            author: page.author,
            image: page.thumbnail,
            latest: episodes(page.latest),
        })
    }

    /// Older episodes of the podcast named `show`.
    pub fn podcast_more(
        &self,
        show: &str,
        next: &str,
    ) -> Result<EpisodesDto, String> {
        self.ytmusic.podcast_more(show, next).map(episodes).map_err(|e| e.to_string())
    }

    pub fn artist(
        &self,
        id: &str,
    ) -> Result<Page, String> {
        let a = self.ytmusic.artist(id).map_err(|e| e.to_string())?;
        Ok(Page {
            title: a.name,
            subtitle: String::new(),
            image: a.thumbnail,
            tracks: tracks(&a.songs),
            albums: a.albums.iter().map(album_tile).collect(),
        })
    }

    pub fn album(
        &self,
        id: &str,
    ) -> Result<Page, String> {
        let a = self.ytmusic.album(id).map_err(|e| e.to_string())?;
        let subtitle = match &a.year {
            Some(year) => format!("{} · {year}", a.artist),
            None => a.artist.clone(),
        };
        Ok(Page {
            title: a.title,
            subtitle,
            image: a.thumbnail,
            tracks: tracks(&a.tracks),
            albums: Vec::new(),
        })
    }

    /// Tracks close to `seed`: its YouTube Music radio, or that of its first search result.
    pub fn similar(
        &self,
        seed: &TrackRef,
    ) -> Result<Vec<TrackRef>, String> {
        let video = if seed.provider == ProviderId::YtMusic {
            Some(seed.id.clone())
        } else {
            let query = format!(
                "{} {}",
                seed.artist.as_deref().unwrap_or_default(),
                seed.title.as_deref().unwrap_or_default()
            );
            let found = self.ytmusic.search_songs(&query).map_err(|e| e.to_string())?;
            found.first().map(|s| s.video_id.clone())
        };
        let Some(video) = video else { return Ok(Vec::new()) };
        let songs = self.ytmusic.radio(&video).map_err(|e| e.to_string())?;
        Ok(songs.iter().filter(|s| s.video_id != video).map(song_ref).collect())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    /// `None` when the text is not synchronized.
    pub start_ms: Option<u64>,
    pub text: String,
    /// Empty when the lyrics are only synchronized line by line.
    pub words: Vec<LyricWord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LyricsDto {
    pub lines: Vec<LyricLine>,
    pub source: &'static str,
    /// Who sent the lyrics, when the source asks to name them.
    pub submitter: Option<String>,
}

/// Lyrics of a track, from the same sources and cache as the desktop application.
pub fn lyrics(
    track: &TrackDto,
    offline: bool,
) -> Result<Option<LyricsDto>, String> {
    use mixtape_lyrics::{Body, Credit, Query};
    let query = Query {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: None,
        duration_ms: u64::from(track.duration_ms.unwrap_or(0)),
        video_id: (track.provider == ProviderId::YtMusic.as_str()).then(|| track.id.clone()),
        isrc: track.isrc.clone(),
    };
    Ok(mixtape_lyrics::fetch(&query, offline)?.map(|found| {
        let lines = match found.body {
            Body::Synced(lines) => lines
                .into_iter()
                .map(|l| LyricLine {
                    start_ms: Some(l.start_ms),
                    words: l
                        .words
                        .into_iter()
                        .map(|w| {
                            let end_ms = w.end();
                            LyricWord { text: w.text, start_ms: w.start_ms, end_ms }
                        })
                        .collect(),
                    text: l.text,
                })
                .collect(),
            Body::Plain(lines) => lines
                .into_iter()
                .map(|text| LyricLine { start_ms: None, text, words: Vec::new() })
                .collect(),
        };
        let (source, submitter) = match found.credit {
            Credit::None => ("", None),
            Credit::Lrclib => ("LRCLIB", None),
            Credit::Unison { submitter, .. } => ("Unison", submitter.map(|s| s.name)),
        };
        LyricsDto { lines, source, submitter }
    }))
}
