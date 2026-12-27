//! YouTube Music provider.
//!
//! - **Navigation**: YouTube Music's internal web API (music.youtube.com), the same as the
//!   website. Search and artist or album pages work without signing in.
//! - **Library**: requires the cookies of a Google session, obtained through the sign-in
//!   window ([`login`]) and kept in the system keychain.
//! - **Streams**: direct addresses from application clients; otherwise the television client,
//!   whose addresses need a JavaScript engine (see [`ScriptRunner`]); otherwise `yt-dlp`, if
//!   it is installed (optional external fallback, on computers only).
//!
//! YouTube changes its protections regularly: everything touching the response format is
//! isolated in `parse`, `clients`, `stream`, `solver` and `scripts`.

mod api;
mod clients;
#[cfg(feature = "login-webview")]
pub mod login;
mod model;
pub mod parse;
mod scripts;
mod solver;
mod stream;
pub mod ytdlp;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, Capabilities, Error, Item, Kind, PlaylistRef, Provider, ProviderId, Result,
    TrackMeta, TrackRef,
};
use serde_json::json;

pub use api::{Cookies, Endpoints, MUSIC_URL, SIGN_IN_URL};
#[doc(hidden)]
pub use clients::{public_key, signed_list};
pub use model::{
    AlbumPage, AlbumRef, AlbumSummary, ArtistPage, ArtistRef, ArtistSummary, Episodes, HomeItem,
    HomePage, HomeShelf, Library, PlaylistSummary, PodcastPage, ReleaseKind, SearchResults, Song,
};
pub use scripts::SolverReleases;
pub use solver::{ScriptRunner, set_script_runner};
pub use stream::{pick_format, yt_dlp_available};

pub const ID: ProviderId = ProviderId::YtMusic;

/// How often the published list of clients is asked for while music plays.
const CLIENTS_AGE: Duration = Duration::from_secs(12 * 3600);

#[derive(Debug)]
pub struct YtMusic {
    endpoints: Endpoints,
    cookies: Option<Cookies>,
    /// `visitorData` provided by the service, sent back in following calls.
    visitor: Mutex<Option<String>>,
    /// Recently seen tracks, for `resolve` without a new call.
    seen: Mutex<HashMap<String, Song>>,
    /// The application clients to ask for a stream, and which ones currently work.
    clients: Arc<clients::ClientSource>,
    health: stream::ClientHealth,
    solver: solver::Solver,
}

impl YtMusic {
    pub fn new(cookies: Option<Cookies>) -> Self {
        Self::with_endpoints(cookies, Endpoints::default())
    }

    pub fn with_endpoints(
        cookies: Option<Cookies>,
        endpoints: Endpoints,
    ) -> Self {
        let scripts = Arc::new(scripts::ScriptSource::new(endpoints.solver.clone()));
        Self {
            clients: Arc::new(clients::ClientSource::new(endpoints.clients.as_deref())),
            endpoints,
            cookies: cookies.filter(Cookies::is_valid),
            visitor: Mutex::new(None),
            seen: Mutex::new(HashMap::new()),
            health: stream::ClientHealth::default(),
            solver: solver::Solver::new(scripts),
        }
    }

    /// True if a Google account is signed in (library available).
    pub fn is_signed_in(&self) -> bool {
        self.cookies.is_some()
    }

    fn call(
        &self,
        method: &str,
        body: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let visitor = self.visitor.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let response = api::music_call(
            &self.endpoints,
            self.cookies.as_ref(),
            visitor.as_deref(),
            method,
            body,
        )?;
        if visitor.is_none()
            && let Some(v) = api::visitor_data(&response)
        {
            *self.visitor.lock().unwrap_or_else(|e| e.into_inner()) = Some(v);
        }
        Ok(response)
    }

    fn remember(
        &self,
        songs: &[Song],
    ) {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        for s in songs {
            seen.insert(s.video_id.clone(), s.clone());
        }
    }

    /// Tracks only (the website's "Songs" filter). Blocking.
    pub fn search_songs(
        &self,
        query: &str,
    ) -> Result<Vec<Song>> {
        let r = self.call("search", json!({ "query": query, "params": api::FILTER_SONGS }))?;
        let songs = parse::songs(&r);
        self.remember(&songs);
        Ok(songs)
    }

    /// The radio of a video: what YouTube Music would play after it, the video itself
    /// usually first. Blocking.
    pub fn radio(
        &self,
        video_id: &str,
    ) -> Result<Vec<Song>> {
        let r = self.call(
            "next",
            json!({
                "videoId": video_id,
                // The automatic "radio" playlist of this video.
                "playlistId": format!("RDAMVM{video_id}"),
                "params": "wAEB",
                "isAudioOnly": true,
                "enablePersistentPlaylistPanel": true,
            }),
        )?;
        let songs = parse::queue(&r);
        self.remember(&songs);
        Ok(songs)
    }

    /// Recommendations of the home page: personal ones when signed in. Blocking.
    pub fn home(&self) -> Result<HomePage> {
        self.home_page(json!({ "browseId": "FEmusic_home" }))
    }

    /// The page following another one, from its [`HomePage::next`] token. Blocking.
    pub fn home_more(
        &self,
        token: &str,
    ) -> Result<HomePage> {
        self.home_page(json!({ "continuation": token }))
    }

    fn home_page(
        &self,
        body: serde_json::Value,
    ) -> Result<HomePage> {
        let r = self.call("browse", body)?;
        let shelves = parse::home(&r);
        let songs: Vec<Song> = shelves
            .iter()
            .flat_map(|s| &s.items)
            .filter_map(|item| match item {
                HomeItem::Song(song) => Some(song.clone()),
                _ => None,
            })
            .collect();
        self.remember(&songs);
        Ok(HomePage { shelves, next: parse::home_continuation(&r) })
    }

    /// Tracks, albums and artists. Blocking.
    pub fn search_all(
        &self,
        query: &str,
    ) -> Result<SearchResults> {
        let songs = self.search_songs(query)?;
        // Albums and artists: search without a filter (best results of each type).
        let (albums, artists) = match self.call("search", json!({ "query": query })) {
            Ok(r) => (parse::albums(&r), parse::artists(&r)),
            Err(_) => (Vec::new(), Vec::new()),
        };
        Ok(SearchResults { songs, albums, artists })
    }

    /// Podcasts, by name. Blocking.
    pub fn search_podcasts(
        &self,
        query: &str,
    ) -> Result<Vec<PlaylistSummary>> {
        let r = self.call("search", json!({ "query": query, "params": api::FILTER_PODCASTS }))?;
        Ok(parse::podcasts(&r))
    }

    /// Podcast episodes. The service does not say how long they last here. Blocking.
    pub fn search_episodes(
        &self,
        query: &str,
    ) -> Result<Vec<Song>> {
        let r = self.call("search", json!({ "query": query, "params": api::FILTER_EPISODES }))?;
        let episodes = parse::songs(&r);
        self.remember(&episodes);
        Ok(episodes)
    }

    /// Page of a podcast (`MPSP...`), with its latest episodes. Blocking.
    pub fn podcast(
        &self,
        id: &str,
    ) -> Result<PodcastPage> {
        let r = self.call("browse", json!({ "browseId": id }))?;
        let page = parse::podcast_page(id, &r);
        self.remember(&page.latest.episodes);
        Ok(page)
    }

    /// Older episodes of the show named `show`, from an [`Episodes::next`] token. Blocking.
    pub fn podcast_more(
        &self,
        show: &str,
        token: &str,
    ) -> Result<Episodes> {
        let r = self.call("browse", json!({ "continuation": token }))?;
        let more = parse::episodes(show, &r);
        self.remember(&more.episodes);
        Ok(more)
    }

    /// Artist photo: that of their page if we know it, otherwise that of the first artist
    /// found under this exact name (case and spaces ignored). Blocking.
    pub fn artist_photo(
        &self,
        name: &str,
        id: Option<&str>,
    ) -> Result<Option<String>> {
        if let Some(id) = id.filter(|id| !id.is_empty())
            && let Ok(page) = self.artist(id)
            && page.thumbnail.is_some()
        {
            return Ok(page.thumbnail);
        }
        Ok(self.find_artist(name)?.and_then(|a| a.thumbnail))
    }

    /// The first artist found under this exact name (case and spaces ignored). Only artists are
    /// searched: a search of everything names a few of them, often not the one asked. Blocking.
    pub fn find_artist(
        &self,
        name: &str,
    ) -> Result<Option<ArtistSummary>> {
        let wanted = name.trim().to_lowercase();
        let r = self.call("search", json!({ "query": name, "params": api::FILTER_ARTISTS }))?;
        Ok(parse::artists(&r).into_iter().find(|a| a.name.trim().to_lowercase() == wanted))
    }

    /// Artist page. Blocking.
    pub fn artist(
        &self,
        id: &str,
    ) -> Result<ArtistPage> {
        let r = self.call("browse", json!({ "browseId": id }))?;
        let page = parse::artist_page(id, &r);
        self.remember(&page.songs);
        Ok(page)
    }

    /// Album page (`MPREb_...`), playlist (ID without `VL`) or podcast. Blocking.
    pub fn album(
        &self,
        id: &str,
    ) -> Result<AlbumPage> {
        if parse::is_podcast(id) {
            let show = self.podcast(id)?;
            return Ok(AlbumPage {
                id: show.id,
                title: show.title,
                artist: show.author,
                year: None,
                thumbnail: show.thumbnail,
                tracks: show.latest.episodes,
            });
        }
        let browse_id = if id.starts_with("MPRE") || id.starts_with("VL") {
            id.to_owned()
        } else {
            format!("VL{id}")
        };
        let r = self.call("browse", json!({ "browseId": browse_id }))?;
        let page = parse::album_page(id, &r);
        self.remember(&page.tracks);
        Ok(page)
    }

    /// Liked tracks and playlists of the signed-in account. Blocking.
    pub fn library(&self) -> Result<Library> {
        if self.cookies.is_none() {
            return Err(Error::NotAuthenticated);
        }
        let page = self.call("browse", json!({ "browseId": "FEmusic_liked_playlists" }))?;
        // An expired session gives no HTTP error: the service answers as to an
        // anonymous visitor. An empty library remains a valid response.
        if api::logged_in(&page) == Some(false) {
            return Err(Error::NotAuthenticated);
        }
        let playlists = parse::playlists(&page)
            .into_iter()
            // "Liked songs" has its own section.
            .filter(|p| p.id != "LM")
            .collect();
        // Liked tracks (thumbs up): automatic playlist `LM`.
        let liked = self.album("LM").map(|p| p.tracks).unwrap_or_default();
        Ok(Library { liked, playlists })
    }

    /// Creates a private playlist in the signed-in account's library and returns
    /// its ID. Blocking.
    pub fn create_playlist(
        &self,
        title: &str,
        video_ids: &[String],
    ) -> Result<String> {
        if self.cookies.is_none() {
            return Err(Error::NotAuthenticated);
        }
        let r = self.call(
            "playlist/create",
            json!({
                "title": title,
                "description": "",
                "privacyStatus": "PRIVATE",
                "videoIds": video_ids,
            }),
        )?;
        r.get("playlistId")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .ok_or(Error::NotAuthenticated)
    }

    /// Audio source of a video. Blocking.
    pub fn stream(
        &self,
        video_id: &str,
    ) -> Result<AudioSource> {
        if video_id.is_empty()
            || !video_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(Error::NotFound(video_id.to_owned()));
        }
        let clients = self.clients.clone();
        // Of no use where nothing can run them.
        let scripts = solver::runner().map(|_| self.solver.scripts().clone());
        // On the side: the track does not wait for it.
        std::thread::spawn(move || {
            clients.refresh(CLIENTS_AGE);
            if let Some(scripts) = scripts {
                scripts.refresh(scripts::AGE);
            }
        });
        let visitor = self.ensure_visitor();
        self.request(video_id, visitor.as_deref())
            .open(&self.clients, &self.health, &self.solver)
    }

    fn request<'a>(
        &'a self,
        video_id: &'a str,
        visitor: Option<&'a str>,
    ) -> stream::Request<'a> {
        stream::Request {
            endpoints: &self.endpoints,
            video_id,
            visitor,
            cookies: self.cookies.as_ref(),
        }
    }

    /// The stream as the television client gives it, whatever the others say (diagnostics).
    /// Needs a [`ScriptRunner`].
    #[doc(hidden)]
    pub fn debug_solved_stream(
        &self,
        video_id: &str,
    ) -> Result<AudioSource> {
        let visitor = self.ensure_visitor();
        self.request(video_id, visitor.as_deref())
            .solved_only(&self.clients, &self.solver)
    }

    /// `visitorData` of the session. Without it (playback started before any
    /// navigation: resume at startup, direct link), `player` requests would go out
    /// anonymous and be limited right away: we get one with a light `browse` call. A failure
    /// does not prevent playback.
    fn ensure_visitor(&self) -> Option<String> {
        let current = || self.visitor.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if current().is_none() {
            let _ = self.call("browse", json!({ "browseId": "FEmusic_home" }));
        }
        current()
    }

    /// Raw response of a page (diagnostics).
    #[doc(hidden)]
    pub fn debug_browse(
        &self,
        browse_id: &str,
    ) -> Result<serde_json::Value> {
        self.call("browse", json!({ "browseId": browse_id }))
    }

    /// Raw response of any call (used to record the responses replayed by the tests).
    #[doc(hidden)]
    pub fn debug_call(
        &self,
        method: &str,
        body: serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.call(method, body)
    }

    pub fn cached(
        &self,
        video_id: &str,
    ) -> Option<Song> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).get(video_id).cloned()
    }
}

fn video_id(track: &TrackRef) -> Result<&str> {
    if track.provider != ID {
        return Err(Error::NotFound(track.to_string()));
    }
    Ok(&track.id)
}

#[async_trait]
impl Provider for YtMusic {
    fn id(&self) -> ProviderId {
        ID
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            requires_premium: false,
            requires_login_for_search: false,
            seek: true,
            gapless: false,
            // No documented ISRC search at YouTube Music.
            isrc_search: false,
        }
    }

    async fn search_wide(
        &self,
        query: &str,
    ) -> Result<Vec<Item>> {
        let r = self.call("search", json!({ "query": query }))?;
        let songs = parse::songs(&r);
        self.remember(&songs);
        Ok(songs
            .into_iter()
            .map(|s| Item::Track { track: s.track_ref(), meta: s.meta() })
            .collect())
    }

    async fn search(
        &self,
        query: &str,
        kind: Kind,
    ) -> Result<Vec<Item>> {
        match kind {
            Kind::Track => Ok(self
                .search_songs(query)?
                .into_iter()
                .map(|s| Item::Track { track: s.track_ref(), meta: s.meta() })
                .collect()),
            Kind::Album => Ok(self
                .search_all(query)?
                .albums
                .into_iter()
                .map(|a| Item::Album { provider: ID, id: a.id, title: a.title, artist: a.artist })
                .collect()),
            Kind::Artist => Ok(self
                .search_all(query)?
                .artists
                .into_iter()
                .map(|a| Item::Artist { provider: ID, id: a.id, name: a.name })
                .collect()),
            Kind::Playlist => {
                Err(Error::Unsupported("YouTube Music: playlist search not supported yet"))
            }
        }
    }

    async fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<TrackMeta> {
        let id = video_id(track)?;
        if let Some(s) = self.cached(id) {
            return Ok(s.meta());
        }
        // No dedicated call: the "watch" page would suffice, but the metadata copied into
        // the reference covers the display.
        Ok(TrackMeta {
            title: track.title.clone().unwrap_or_default(),
            artists: track.artist.iter().cloned().collect(),
            album: None,
            duration_ms: track.duration_ms,
            isrc: track.isrc.clone(),
            artwork_url: None,
        })
    }

    async fn open_stream(
        &self,
        track: &TrackRef,
    ) -> Result<AudioSource> {
        self.stream(video_id(track)?)
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Ok(self
            .library()?
            .playlists
            .into_iter()
            .map(|p| PlaylistRef { provider: ID, id: p.id, title: p.title, track_count: None })
            .collect())
    }
}
