//! API Web de Spotify (`api.spotify.com/v1`) avec le Client ID de l'utilisateur :
//! compte, playlists, titres likés, recherche et métadonnées.

use std::sync::{Arc, Mutex};

use mixtape_provider::{Error, Result, TrackMeta, TrackRef};
use serde_json::Value;

use crate::ID;
use crate::oauth::{self, Token};

const API: &str = "https://api.spotify.com/v1";
/// Plafond de pistes lues pour une playlist ou les titres likés.
const MAX_TRACKS: usize = 2000;

/// Droits demandés à l'utilisateur pour l'API Web.
pub const SCOPES: &[&str] = &[
    "user-read-private",
    "playlist-read-private",
    "playlist-read-collaborative",
    "user-library-read",
];
/// Adresse de retour à déclarer dans l'application Spotify de l'utilisateur.
pub const REDIRECT_PORT: u16 = 8899;
pub const REDIRECT_PATH: &str = "/callback";

/// Abonnement du compte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Product {
    Premium,
    /// Compte gratuit (ou « open ») : pas de lecture par librespot.
    Free,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub product: Product,
}

/// Piste telle que décrite par l'API Web.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: u32,
    pub isrc: Option<String>,
    pub artwork_url: Option<String>,
    /// Lisible dans le pays du compte (`is_playable`, absent = on suppose oui).
    pub playable: bool,
}

impl Track {
    pub fn meta(&self) -> TrackMeta {
        TrackMeta {
            title: self.title.clone(),
            artists: self.artists.clone(),
            album: self.album.clone(),
            duration_ms: Some(self.duration_ms),
            isrc: self.isrc.clone(),
            artwork_url: self.artwork_url.clone(),
        }
    }

    pub fn track_ref(&self) -> TrackRef {
        TrackRef {
            provider: ID,
            id: self.id.clone(),
            isrc: self.isrc.clone(),
            title: Some(self.title.clone()),
            artist: Some(self.artists.join(", ")),
            duration_ms: Some(self.duration_ms),
            artwork_url: self.artwork_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub owner: String,
    pub image: Option<String>,
    pub track_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistPage {
    pub playlist: Playlist,
    pub description: Option<String>,
    pub tracks: Vec<Track>,
}

/// Appelé quand Spotify remplace le jeton de renouvellement, pour l'enregistrer.
pub type OnRefreshToken = Arc<dyn Fn(&str) + Send + Sync>;

pub struct WebApi {
    client_id: String,
    token: Mutex<Token>,
    on_refresh: Option<OnRefreshToken>,
    account: Mutex<Option<Account>>,
    agent: ureq::Agent,
}

impl std::fmt::Debug for WebApi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebApi")
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

impl WebApi {
    pub fn new(client_id: String, token: Token, on_refresh: Option<OnRefreshToken>) -> Self {
        Self {
            client_id,
            token: Mutex::new(token),
            on_refresh,
            account: Mutex::new(None),
            agent: oauth::agent(),
        }
    }

    /// À partir d'un jeton de renouvellement enregistré (le jeton d'accès sera
    /// demandé au premier appel).
    pub fn from_refresh_token(
        client_id: String,
        refresh: String,
        on_refresh: Option<OnRefreshToken>,
    ) -> Self {
        let token = Token {
            access: String::new(),
            refresh,
            expires_at: std::time::Instant::now(),
        };
        Self::new(client_id, token, on_refresh)
    }

    pub fn refresh_token(&self) -> String {
        self.lock_token().refresh.clone()
    }

    fn lock_token(&self) -> std::sync::MutexGuard<'_, Token> {
        self.token.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Jeton d'accès valide (renouvelé au besoin). Le verrou est gardé pendant
    /// le renouvellement, exprès : Spotify peut remplacer le jeton de
    /// renouvellement, et deux renouvellements simultanés avec l'ancien
    /// invalideraient la session.
    fn access(&self, force: bool) -> Result<String> {
        let mut token = self.lock_token();
        if force || token.access.is_empty() || token.stale() {
            let fresh = oauth::refresh(&self.client_id, &token.refresh)?;
            if fresh.refresh != token.refresh
                && let Some(cb) = &self.on_refresh
            {
                cb(&fresh.refresh);
            }
            *token = fresh;
        }
        Ok(token.access.clone())
    }

    fn get(&self, url: &str) -> Result<Value> {
        let url = if url.starts_with("https://") {
            url.to_owned()
        } else {
            format!("{API}{url}")
        };
        let mut retried = false;
        loop {
            let access = self.access(retried)?;
            let mut response = self
                .agent
                .get(&url)
                .header("Authorization", &format!("Bearer {access}"))
                .header("Accept", "application/json")
                .call()
                .map_err(|e| Error::Network(e.to_string()))?;
            let status = response.status().as_u16();
            if status == 401 && !retried {
                retried = true;
                continue;
            }
            if !(200..300).contains(&status) {
                let wait = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                return Err(map_status(status, wait.as_deref(), path_of(&url)));
            }
            let text = response
                .body_mut()
                .read_to_string()
                .map_err(|e| Error::Network(e.to_string()))?;
            return serde_json::from_str(&text)
                .map_err(|e| Error::Other(format!("réponse Spotify illisible : {e}")));
        }
    }

    /// Parcourt une liste paginée (`items` + `next`), jusqu'à `max` éléments.
    fn paged(&self, first: &str, max: usize, mut each: impl FnMut(&Value)) -> Result<()> {
        let mut next = Some(first.to_owned());
        let mut seen = 0;
        while let Some(url) = next.take() {
            let before = seen;
            let page = self.get(&url)?;
            // Réponse d'une recherche : la page est sous `tracks`.
            let page = page
                .get("tracks")
                .filter(|t| t.get("items").is_some())
                .unwrap_or(&page);
            for item in page
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                each(item);
                seen += 1;
            }
            // Page vide ou lien qui reboucle : on s'arrête plutôt que tourner sans fin.
            if seen < max && seen > before {
                next = page
                    .get("next")
                    .and_then(Value::as_str)
                    .filter(|n| *n != url)
                    .map(str::to_owned);
            }
        }
        Ok(())
    }

    /// Compte connecté (mis en cache).
    pub fn account(&self) -> Result<Account> {
        if let Some(a) = self
            .account
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Ok(a);
        }
        let account = parse_account(&self.get("/me")?)
            .ok_or_else(|| Error::Other("profil Spotify illisible".into()))?;
        *self.account.lock().unwrap_or_else(|e| e.into_inner()) = Some(account.clone());
        Ok(account)
    }

    pub fn cached_account(&self) -> Option<Account> {
        self.account
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut out = Vec::new();
        self.paged("/me/playlists?limit=50", 500, |p| {
            out.extend(parse_playlist(p))
        })?;
        Ok(out)
    }

    /// Playlist et ses pistes (les épisodes et fichiers locaux sont ignorés).
    pub fn playlist(&self, id: &str) -> Result<PlaylistPage> {
        let id = check_id(id)?;
        let head = self.get(&format!(
            "/playlists/{id}?fields=id,name,description,owner(display_name,id),images,tracks(total)"
        ))?;
        let playlist = parse_playlist(&head)
            .ok_or_else(|| Error::Other("playlist Spotify illisible".into()))?;
        let mut tracks = Vec::new();
        self.paged(
            &format!("/playlists/{id}/tracks?limit=100&additional_types=track"),
            MAX_TRACKS,
            |item| tracks.extend(item_track(item)),
        )?;
        Ok(PlaylistPage {
            description: head
                .get("description")
                .and_then(Value::as_str)
                .map(clean_description)
                .filter(|d| !d.is_empty()),
            playlist,
            tracks,
        })
    }

    /// Titres likés.
    pub fn liked(&self) -> Result<Vec<Track>> {
        let mut tracks = Vec::new();
        self.paged("/me/tracks?limit=50", MAX_TRACKS, |item| {
            tracks.extend(item_track(item))
        })?;
        Ok(tracks)
    }

    pub fn search_tracks(&self, query: &str, limit: u32) -> Result<Vec<Track>> {
        let v = self.get(&format!(
            "/search?type=track&limit={}&q={}",
            limit.clamp(1, 10),
            oauth::encode(query)
        ))?;
        Ok(v.pointer("/tracks/items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(parse_track)
            .collect())
    }

    pub fn track(&self, id: &str) -> Result<Track> {
        let id = check_id(id)?;
        parse_track(&self.get(&format!("/tracks/{id}"))?)
            .ok_or_else(|| Error::NotFound(format!("spotify:track:{id}")))
    }
}

fn path_of(url: &str) -> &str {
    url.strip_prefix(API)
        .unwrap_or(url)
        .split('?')
        .next()
        .unwrap_or("")
}

fn map_status(status: u16, retry_after: Option<&str>, path: &str) -> Error {
    match status {
        401 => Error::NotAuthenticated,
        403 => Error::Other(format!(
            "Spotify refuse l'accès à {path} : l'application du Client ID doit autoriser ce compte (onglet « User Management » du tableau de bord Spotify)"
        )),
        404 => Error::NotFound(path.to_owned()),
        429 => Error::Network(format!(
            "trop de requêtes vers Spotify, réessayez dans {} s",
            retry_after.unwrap_or("quelques")
        )),
        s => Error::Network(format!("Spotify a répondu {s} ({path})")),
    }
}

/// Identifiant base62 de 22 caractères.
pub(crate) fn check_id(id: &str) -> Result<&str> {
    if id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Ok(id)
    } else {
        Err(Error::NotFound(id.to_owned()))
    }
}

/// Les descriptions de playlist contiennent des entités HTML et des liens.
fn clean_description(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_owned()
}

fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// Plus grande image d'une liste `images`.
fn best_image(v: &Value) -> Option<String> {
    v.get("images")
        .and_then(Value::as_array)?
        .iter()
        .max_by_key(|i| i.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|i| str_of(i, "url"))
        .map(str::to_owned)
}

pub(crate) fn parse_account(v: &Value) -> Option<Account> {
    let id = str_of(v, "id")?.to_owned();
    let name = str_of(v, "display_name")
        .filter(|n| !n.is_empty())
        .unwrap_or(&id)
        .to_owned();
    let product = match str_of(v, "product") {
        Some("premium") => Product::Premium,
        _ => Product::Free,
    };
    Some(Account { id, name, product })
}

pub(crate) fn parse_track(v: &Value) -> Option<Track> {
    // Épisodes et fichiers locaux : pas d'identifiant de piste lisible.
    if str_of(v, "type").is_some_and(|t| t != "track")
        || v.get("is_local") == Some(&Value::Bool(true))
    {
        return None;
    }
    let id = str_of(v, "id")?.to_owned();
    let album = v.get("album");
    Some(Track {
        id,
        title: str_of(v, "name")?.to_owned(),
        artists: v
            .get("artists")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| str_of(x, "name").map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        album: album.and_then(|a| str_of(a, "name")).map(str::to_owned),
        duration_ms: v
            .get("duration_ms")
            .and_then(Value::as_u64)
            .and_then(|d| u32::try_from(d).ok())
            .unwrap_or(0),
        isrc: v
            .pointer("/external_ids/isrc")
            .and_then(Value::as_str)
            .map(str::to_ascii_uppercase),
        artwork_url: album.and_then(best_image),
        playable: v
            .get("is_playable")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    })
}

/// Élément d'une playlist ou des titres likés : `{ "track": {…} }` (ou `item`).
fn item_track(item: &Value) -> Option<Track> {
    item.get("track")
        .or_else(|| item.get("item"))
        .filter(|t| !t.is_null())
        .and_then(parse_track)
}

pub(crate) fn parse_playlist(v: &Value) -> Option<Playlist> {
    Some(Playlist {
        id: str_of(v, "id")?.to_owned(),
        title: str_of(v, "name")?.to_owned(),
        owner: v
            .get("owner")
            .and_then(|o| str_of(o, "display_name").or_else(|| str_of(o, "id")))
            .unwrap_or_default()
            .to_owned(),
        image: best_image(v),
        track_count: v
            .get("tracks")
            .or_else(|| v.get("items"))
            .and_then(|t| t.get("total"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_track() {
        let v = json!({
            "type": "track", "id": "4uLU6hMCjMI75M1A2tKUQC", "name": "Never Gonna Give You Up",
            "duration_ms": 213573, "is_playable": true,
            "artists": [{"name": "Rick Astley"}],
            "album": {"name": "Whenever You Need Somebody", "images": [
                {"url": "small", "width": 64}, {"url": "large", "width": 640}]},
            "external_ids": {"isrc": "gbarl9300135"}
        });
        let t = parse_track(&v).unwrap();
        assert_eq!(t.title, "Never Gonna Give You Up");
        assert_eq!(t.artists, ["Rick Astley"]);
        assert_eq!(t.duration_ms, 213_573);
        assert_eq!(t.isrc.as_deref(), Some("GBARL9300135"));
        assert_eq!(t.artwork_url.as_deref(), Some("large"));
        let r = t.track_ref();
        assert_eq!(r.provider, ID);
        assert_eq!(r.artist.as_deref(), Some("Rick Astley"));

        // Épisode, fichier local, piste supprimée : ignorés.
        assert!(parse_track(&json!({"type": "episode", "id": "x", "name": "e"})).is_none());
        assert!(item_track(&json!({"track": null})).is_none());
        assert!(
            item_track(&json!({"track": {"id": null, "name": "local", "is_local": true}}))
                .is_none()
        );
    }

    #[test]
    fn parses_account_and_playlist() {
        let a = parse_account(&json!({"id": "u1", "display_name": "", "product": "free"})).unwrap();
        assert_eq!(a.name, "u1");
        assert_eq!(a.product, Product::Free);
        let a = parse_account(&json!({"id": "u1", "display_name": "Ana", "product": "premium"}))
            .unwrap();
        assert_eq!(a.product, Product::Premium);

        let p = parse_playlist(&json!({
            "id": "37i9dQZF1DXcBWIGoYBM5M", "name": "Today's Top Hits",
            "owner": {"display_name": "Spotify"}, "images": [], "tracks": {"total": 50}
        }))
        .unwrap();
        assert_eq!(p.owner, "Spotify");
        assert_eq!(p.track_count, Some(50));
        assert_eq!(p.image, None);
    }

    #[test]
    fn cleans_description() {
        assert_eq!(
            clean_description("Le meilleur &amp; le reste. <a href=\"x\">Lien</a>"),
            "Le meilleur & le reste. Lien"
        );
    }

    #[test]
    fn checks_ids() {
        assert!(check_id("4uLU6hMCjMI75M1A2tKUQC").is_ok());
        assert!(check_id("../me").is_err());
    }
}
