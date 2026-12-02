//! Provider SoundCloud.
//!
//! Deux façons de se connecter, choisies par l'utilisateur dans les réglages :
//!
//! - **API officielle** : l'utilisateur fournit sa propre application SoundCloud
//!   (identifiant et secret, compte Artist Pro). On obtient un jeton par le flux
//!   `client_credentials` et on appelle `api.soundcloud.com`.
//! - **client_id saisi** : l'utilisateur colle un `client_id` qu'il fournit
//!   lui-même ; on appelle l'API v2 utilisée par le site (`api-v2.soundcloud.com`).
//!   Ce mode n'est pas officiel et est signalé comme tel dans les réglages.
//!
//! Le provider n'extrait aucun identifiant tout seul : sans réglage, il répond
//! `Error::NotAuthenticated`.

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

/// Identifiants fournis par l'utilisateur.
#[derive(Clone, PartialEq, Eq)]
pub enum Credentials {
    /// Application SoundCloud de l'utilisateur (API officielle).
    Official { client_id: String, client_secret: String },
    /// `client_id` saisi par l'utilisateur, pour l'API v2 du site (non officielle).
    WebClientId(String),
}

impl std::fmt::Debug for Credentials {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        // Jamais de secret dans les journaux.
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
    /// Pistes vues récemment (résultats de recherche), pour ouvrir le flux sans
    /// redemander la piste.
    seen: Mutex<HashMap<u64, Track>>,
}

impl SoundCloud {
    pub fn new(credentials: Option<Credentials>) -> Self {
        Self::with_endpoints(credentials, Endpoints::default())
    }

    /// Avec d'autres adresses d'API (tests).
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

    /// En-tête d'autorisation pour l'API officielle (jeton renouvelé au besoin).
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

    /// Recherche de titres (bloquant : à appeler depuis un thread d'arrière-plan).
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

    /// Avatar du compte qui a publié la piste, en 500×500 (bloquant).
    /// `None` pour l'avatar par défaut de SoundCloud.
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

    /// Source audio d'une piste (bloquant).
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
                            "flux chiffré (DRM) : SoundCloud ne propose pas de version lisible de ce titre"
                        } else {
                            "aucun flux lisible pour ce titre"
                        },
                    ));
                }
                // Chaque version est essayée à son tour : SoundCloud en retire
                // parfois une (404) alors qu'une autre répond encore.
                let mut failures = Vec::new();
                for choice in &candidates {
                    match api::v2_stream(client_id, &track, choice) {
                        Ok(source) => return Ok(source),
                        Err(Error::NotAuthenticated) => return Err(Error::NotAuthenticated),
                        Err(e) => failures.push(format!("{} : {}", choice.label, short(&e))),
                    }
                }
                Err(Error::Other(format!(
                    "aucune version du flux n'a répondu ({})",
                    failures.join(" ; ")
                )))
            }
        }
    }
}

/// Erreur courte, sans adresse (qui contient le client_id).
fn short(e: &Error) -> String {
    match e {
        Error::NotFound(_) => "introuvable".into(),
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
            return Err(Error::Unsupported(
                "SoundCloud : seule la recherche de titres est prise en charge",
            ));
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
        Err(Error::Unsupported("playlists SoundCloud : prévu plus tard"))
    }
}
