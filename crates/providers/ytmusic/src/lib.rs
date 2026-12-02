//! Provider YouTube Music.
//!
//! - **Navigation** : API web interne de music.youtube.com, la même que le site.
//!   La recherche et les pages d'artiste ou d'album marchent sans connexion.
//! - **Bibliothèque** : demande les cookies d'une session Google, obtenus par la
//!   fenêtre de connexion ([`login`]) et gardés dans le coffre du système.
//! - **Flux** : adresses directes des clients d'application ; sinon `yt-dlp`, s'il
//!   est installé (secours externe facultatif).
//!
//! YouTube change ses protections régulièrement : tout ce qui touche au format des
//! réponses est isolé dans `parse` et `stream`.

mod api;
#[cfg(feature = "login-webview")]
pub mod login;
mod model;
pub mod parse;
mod stream;
pub mod ytdlp;

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, Capabilities, Error, Item, Kind, PlaylistRef, Provider, ProviderId, Result,
    TrackMeta, TrackRef,
};
use serde_json::json;

pub use api::{Cookies, Endpoints};
pub use model::{
    AlbumPage, AlbumRef, AlbumSummary, ArtistPage, ArtistRef, ArtistSummary, Library,
    PlaylistSummary, SearchResults, Song,
};
pub use stream::{pick_format, yt_dlp_available};

pub const ID: ProviderId = ProviderId::YtMusic;

#[derive(Debug)]
pub struct YtMusic {
    endpoints: Endpoints,
    cookies: Option<Cookies>,
    /// `visitorData` donné par le service, renvoyé dans les appels suivants.
    visitor: Mutex<Option<String>>,
    /// Pistes vues récemment, pour `resolve` sans nouvel appel.
    seen: Mutex<HashMap<String, Song>>,
    /// Quels clients d'application marchent en ce moment (voir [`stream`]).
    clients: stream::ClientHealth,
}

impl YtMusic {
    pub fn new(cookies: Option<Cookies>) -> Self {
        Self::with_endpoints(cookies, Endpoints::default())
    }

    pub fn with_endpoints(cookies: Option<Cookies>, endpoints: Endpoints) -> Self {
        Self {
            endpoints,
            cookies: cookies.filter(Cookies::is_valid),
            visitor: Mutex::new(None),
            seen: Mutex::new(HashMap::new()),
            clients: stream::ClientHealth::default(),
        }
    }

    /// Vrai si un compte Google est connecté (bibliothèque disponible).
    pub fn is_signed_in(&self) -> bool {
        self.cookies.is_some()
    }

    fn call(&self, method: &str, body: serde_json::Value) -> Result<serde_json::Value> {
        let visitor = self
            .visitor
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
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

    fn remember(&self, songs: &[Song]) {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        for s in songs {
            seen.insert(s.video_id.clone(), s.clone());
        }
    }

    /// Titres seuls (filtre « Titres » du site). Bloquant.
    pub fn search_songs(&self, query: &str) -> Result<Vec<Song>> {
        let r = self.call(
            "search",
            json!({ "query": query, "params": api::FILTER_SONGS }),
        )?;
        let songs = parse::songs(&r);
        self.remember(&songs);
        Ok(songs)
    }

    /// Titres, albums et artistes. Bloquant.
    pub fn search_all(&self, query: &str) -> Result<SearchResults> {
        let songs = self.search_songs(query)?;
        // Albums et artistes : recherche sans filtre (meilleurs résultats de chaque type).
        let (albums, artists) = match self.call("search", json!({ "query": query })) {
            Ok(r) => (parse::albums(&r), parse::artists(&r)),
            Err(_) => (Vec::new(), Vec::new()),
        };
        Ok(SearchResults {
            songs,
            albums,
            artists,
        })
    }

    /// Photo d'un artiste : celle de sa page si on la connaît, sinon celle du
    /// premier artiste trouvé sous ce nom exact (casse et espaces ignorés). Bloquant.
    pub fn artist_photo(&self, name: &str, id: Option<&str>) -> Result<Option<String>> {
        if let Some(id) = id.filter(|id| !id.is_empty())
            && let Ok(page) = self.artist(id)
            && page.thumbnail.is_some()
        {
            return Ok(page.thumbnail);
        }
        let wanted = name.trim().to_lowercase();
        let r = self.call(
            "search",
            json!({ "query": name, "params": api::FILTER_ARTISTS }),
        )?;
        Ok(parse::artists(&r)
            .into_iter()
            .find(|a| a.name.trim().to_lowercase() == wanted)
            .and_then(|a| a.thumbnail))
    }

    /// Page d'un artiste. Bloquant.
    pub fn artist(&self, id: &str) -> Result<ArtistPage> {
        let r = self.call("browse", json!({ "browseId": id }))?;
        let page = parse::artist_page(id, &r);
        self.remember(&page.songs);
        Ok(page)
    }

    /// Page d'un album (`MPREb_…`) ou d'une playlist (identifiant sans `VL`). Bloquant.
    pub fn album(&self, id: &str) -> Result<AlbumPage> {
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

    /// Titres aimés et playlists du compte connecté. Bloquant.
    pub fn library(&self) -> Result<Library> {
        if self.cookies.is_none() {
            return Err(Error::NotAuthenticated);
        }
        let page = self.call("browse", json!({ "browseId": "FEmusic_liked_playlists" }))?;
        // Une session expirée ne donne pas d'erreur HTTP : le service répond comme
        // à un visiteur anonyme. Une bibliothèque vide reste une réponse valide.
        if api::logged_in(&page) == Some(false) {
            return Err(Error::NotAuthenticated);
        }
        let playlists = parse::playlists(&page)
            .into_iter()
            // « Titres aimés » a sa propre section.
            .filter(|p| p.id != "LM")
            .collect();
        // Titres aimés (pouce levé) : playlist automatique `LM`.
        let liked = self.album("LM").map(|p| p.tracks).unwrap_or_default();
        Ok(Library { liked, playlists })
    }

    /// Crée une playlist privée dans la bibliothèque du compte connecté et
    /// renvoie son identifiant. Bloquant.
    pub fn create_playlist(&self, title: &str, video_ids: &[String]) -> Result<String> {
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

    /// Source audio d'une vidéo. Bloquant.
    pub fn stream(&self, video_id: &str) -> Result<AudioSource> {
        if video_id.is_empty()
            || !video_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(Error::NotFound(video_id.to_owned()));
        }
        let visitor = self.ensure_visitor();
        stream::open(
            &self.endpoints,
            video_id,
            visitor.as_deref(),
            self.cookies.as_ref(),
            &self.clients,
        )
    }

    /// `visitorData` de la session. Sans lui (lecture lancée avant toute
    /// navigation : reprise au démarrage, lien direct), les requêtes `player`
    /// partiraient anonymes et seraient limitées d'emblée : on en obtient un
    /// par un appel `browse` léger. Un échec n'empêche pas la lecture.
    fn ensure_visitor(&self) -> Option<String> {
        let current = || {
            self.visitor
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        };
        if current().is_none() {
            let _ = self.call("browse", json!({ "browseId": "FEmusic_home" }));
        }
        current()
    }

    /// Réponse brute d'une page (diagnostic).
    #[doc(hidden)]
    pub fn debug_browse(&self, browse_id: &str) -> Result<serde_json::Value> {
        self.call("browse", json!({ "browseId": browse_id }))
    }

    pub fn cached(&self, video_id: &str) -> Option<Song> {
        self.seen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(video_id)
            .cloned()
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
            // Pas de recherche par ISRC documentée chez YouTube Music.
            isrc_search: false,
        }
    }

    async fn search(&self, query: &str, kind: Kind) -> Result<Vec<Item>> {
        match kind {
            Kind::Track => Ok(self
                .search_songs(query)?
                .into_iter()
                .map(|s| Item::Track {
                    track: s.track_ref(),
                    meta: s.meta(),
                })
                .collect()),
            Kind::Album => Ok(self
                .search_all(query)?
                .albums
                .into_iter()
                .map(|a| Item::Album {
                    provider: ID,
                    id: a.id,
                    title: a.title,
                    artist: a.artist,
                })
                .collect()),
            Kind::Artist => Ok(self
                .search_all(query)?
                .artists
                .into_iter()
                .map(|a| Item::Artist {
                    provider: ID,
                    id: a.id,
                    name: a.name,
                })
                .collect()),
            Kind::Playlist => Err(Error::Unsupported(
                "YouTube Music : recherche de playlists pas encore prise en charge",
            )),
        }
    }

    async fn resolve(&self, track: &TrackRef) -> Result<TrackMeta> {
        let id = video_id(track)?;
        if let Some(s) = self.cached(id) {
            return Ok(s.meta());
        }
        // Pas d'appel dédié : la page « watch » suffirait, mais les métadonnées
        // copiées dans la référence couvrent l'affichage.
        Ok(TrackMeta {
            title: track.title.clone().unwrap_or_default(),
            artists: track.artist.iter().cloned().collect(),
            album: None,
            duration_ms: track.duration_ms,
            isrc: track.isrc.clone(),
            artwork_url: None,
        })
    }

    async fn open_stream(&self, track: &TrackRef) -> Result<AudioSource> {
        self.stream(video_id(track)?)
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Ok(self
            .library()?
            .playlists
            .into_iter()
            .map(|p| PlaylistRef {
                provider: ID,
                id: p.id,
                title: p.title,
                track_count: None,
            })
            .collect())
    }
}
