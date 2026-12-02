//! Provider Spotify.
//!
//! - Métadonnées, playlists et titres likés : API Web, avec le Client ID de
//!   l'application Spotify de l'utilisateur (OAuth PKCE, pas de secret).
//! - Lecture : librespot, avec sa propre connexion. Spotify la réserve aux
//!   comptes Premium ; un compte gratuit garde l'API Web, et ses pistes passent
//!   par le repli entre services.
//! - [`public`] : métadonnées publiques d'une piste à partir de son lien, sans
//!   compte (repli entre services).
//!
//! Deux façons de se connecter, comme SoundCloud :
//!
//! - **Officielle** : l'application Spotify de l'utilisateur (Client ID, PKCE) pour
//!   l'API Web, puis librespot pour la lecture ([`login`]).
//! - **Non officielle** : librespot seul, sans Client ID ([`login_playback`]). La
//!   lecture marche (compte Premium), les métadonnées passent par [`public`] ;
//!   pas de playlists ni de titres likés. Elle repose sur l'identifiant client
//!   d'un autre logiciel et peut cesser de marcher si Spotify change son protocole.
//!
//! Les secrets (jeton de renouvellement, identifiants de librespot) sont rendus à
//! l'appelant, qui les garde dans le coffre du système.

mod isolated;
mod oauth;
mod playback;
pub mod public;
pub mod web;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use mixtape_provider::{
    AudioSource, AuthKind, AuthMode, Capabilities, Error, Item, Kind, PlaylistRef, Provider,
    ProviderId, Result, TrackMeta, TrackRef,
};
use tokio::runtime::Runtime;

pub use isolated::{LOGIN_ARG, run_child as run_login_child};
pub use playback::PlaybackCredentials;
pub use web::{Account, OnRefreshToken, Playlist, PlaylistPage, Product, Track, WebApi};

pub const ID: ProviderId = ProviderId::Spotify;

/// Adresse de retour à déclarer dans l'application Spotify de l'utilisateur.
pub fn redirect_uri() -> String {
    oauth::Client {
        client_id: "",
        port: web::REDIRECT_PORT,
        path: web::REDIRECT_PATH,
    }
    .redirect_uri()
}

/// Secrets à garder dans le coffre du système.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Secrets {
    /// Jeton de renouvellement de l'API Web.
    pub web_refresh: String,
    /// Identifiants réutilisables de librespot (absents pour un compte gratuit).
    pub playback: Option<PlaybackCredentials>,
}

/// Ce que l'app sait de la lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackStatus {
    /// Lecture disponible (ou pas encore vérifiée).
    Ready,
    /// Compte gratuit : Spotify refuse la lecture.
    PremiumRequired,
    /// Pas d'identifiants de librespot.
    Unavailable,
    /// La connexion de librespot a échoué.
    Failed(String),
}

/// Résultat d'une connexion réussie (au moins l'API Web).
#[derive(Debug, Clone)]
pub struct LoginOutcome {
    pub secrets: Secrets,
    pub account: Account,
    pub playback: PlaybackStatus,
}

/// Connexion complète : API Web (Client ID de l'utilisateur), puis lecture
/// (librespot) si le compte est Premium. Deux pages s'ouvrent dans le navigateur.
/// Bloquant : à lancer en arrière-plan ; `cancel` interrompt l'attente.
pub fn login(client_id: &str, cancel: &AtomicBool) -> Result<LoginOutcome> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(Error::Other("Client ID Spotify manquant".into()));
    }
    let client = oauth::Client {
        client_id,
        port: web::REDIRECT_PORT,
        path: web::REDIRECT_PATH,
    };
    let token = oauth::authorize(&client, web::SCOPES, cancel)?;
    let api = WebApi::new(client_id.to_owned(), token, None);
    let account = api.account()?;
    let (playback, credentials) = match account.product {
        Product::Free => (PlaybackStatus::PremiumRequired, None),
        Product::Premium => {
            let result = playback::runtime().and_then(|rt| playback::login(&rt, cancel));
            match result {
                Ok(p) if p.premium == Some(false) => (PlaybackStatus::PremiumRequired, None),
                Ok(p) => (PlaybackStatus::Ready, Some(p.credentials)),
                Err(Error::PremiumRequired) => (PlaybackStatus::PremiumRequired, None),
                Err(e) => (PlaybackStatus::Failed(e.to_string()), None),
            }
        }
    };
    Ok(LoginOutcome {
        secrets: Secrets {
            web_refresh: api.refresh_token(),
            playback: credentials,
        },
        account,
        playback,
    })
}

/// Résultat de la connexion non officielle : la lecture seule.
#[derive(Debug, Clone)]
pub struct PlaybackOutcome {
    /// Identifiants de librespot (absents pour un compte gratuit).
    pub credentials: Option<PlaybackCredentials>,
    pub playback: PlaybackStatus,
}

/// Connexion non officielle : librespot seul, sans Client ID ni API Web. Une page
/// s'ouvre dans le navigateur. Bloquant : à lancer en arrière-plan ; `cancel`
/// interrompt l'attente.
///
/// librespot arrête tout le processus pour un compte gratuit : la connexion se
/// fait donc dans un sous-processus ([`LOGIN_ARG`], [`run_login_child`]).
pub fn login_playback(cancel: &AtomicBool) -> Result<PlaybackOutcome> {
    isolated::login(cancel)
}

/// Modes de connexion, l'officiel d'abord.
pub const AUTH_MODES: &[AuthMode] = &[
    AuthMode::official(AuthKind::OAuthPkce, "auth-spotify-app"),
    AuthMode::unofficial(AuthKind::OAuthPkce, "auth-spotify-librespot"),
];

/// Configuration d'un compte connecté.
pub struct Config {
    /// Client ID de l'application de l'utilisateur ; vide en mode non officiel.
    pub client_id: String,
    pub secrets: Secrets,
    /// Appelé quand Spotify remplace le jeton de renouvellement.
    pub on_refresh: Option<OnRefreshToken>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub struct Spotify {
    web: Option<WebApi>,
    streamer: Option<playback::Streamer>,
    playback: Mutex<PlaybackStatus>,
    /// Gardé pour que les flux ouverts survivent au provider.
    _rt: Option<Arc<Runtime>>,
}

impl Spotify {
    /// Sans compte : seules les métadonnées publiques ([`public`]) servent.
    pub fn disconnected() -> Self {
        Self {
            web: None,
            streamer: None,
            playback: Mutex::new(PlaybackStatus::Unavailable),
            _rt: None,
        }
    }

    pub fn new(config: Option<Config>) -> Self {
        // Connexion officielle (API Web) et/ou lecture seule (non officielle).
        let Some(config) = config
            .filter(|c| !c.secrets.web_refresh.is_empty() || c.secrets.playback.is_some())
        else {
            return Self::disconnected();
        };
        let web = (!config.secrets.web_refresh.is_empty() && !config.client_id.is_empty()).then(
            || {
                WebApi::from_refresh_token(
                    config.client_id.clone(),
                    config.secrets.web_refresh.clone(),
                    config.on_refresh.clone(),
                )
            },
        );
        let rt = config
            .secrets
            .playback
            .as_ref()
            .and_then(|_| playback::runtime().ok());
        let streamer = rt
            .clone()
            .zip(config.secrets.playback.as_ref())
            .and_then(|(rt, creds)| playback::Streamer::new(rt, creds));
        let status = if streamer.is_some() {
            PlaybackStatus::Ready
        } else {
            PlaybackStatus::Unavailable
        };
        Self {
            web,
            streamer,
            playback: Mutex::new(status),
            _rt: rt,
        }
    }

    /// Compte connecté à l'API Web (connexion officielle).
    pub fn is_connected(&self) -> bool {
        self.web.is_some()
    }

    /// Une session de lecture est enregistrée (connexion officielle ou non).
    pub fn has_playback(&self) -> bool {
        self.streamer.is_some()
    }

    pub fn playback_status(&self) -> PlaybackStatus {
        self.playback
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn set_playback(&self, status: PlaybackStatus) {
        *self.playback.lock().unwrap_or_else(|e| e.into_inner()) = status;
    }

    /// La lecture directe est-elle possible (sinon : repli entre services) ?
    pub fn can_stream(&self) -> bool {
        self.streamer.is_some() && self.playback_status() == PlaybackStatus::Ready
    }

    fn web(&self) -> Result<&WebApi> {
        self.web.as_ref().ok_or(Error::NotAuthenticated)
    }

    /// Compte (bloquant ; mis en cache).
    pub fn account(&self) -> Result<Account> {
        self.web()?.account()
    }

    pub fn cached_account(&self) -> Option<Account> {
        self.web.as_ref().and_then(WebApi::cached_account)
    }

    /// Ouvre la session de lecture et vérifie l'abonnement (bloquant).
    pub fn warm_up(&self) {
        if let Some(s) = &self.streamer {
            match s.warm_up() {
                Ok(Some(false)) | Err(Error::PremiumRequired) => {
                    self.set_playback(PlaybackStatus::PremiumRequired)
                }
                Ok(_) => self.set_playback(PlaybackStatus::Ready),
                Err(e) => self.set_playback(PlaybackStatus::Failed(e.to_string())),
            }
        }
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        self.web()?.playlists()
    }

    pub fn playlist(&self, id: &str) -> Result<PlaylistPage> {
        self.web()?.playlist(id)
    }

    pub fn liked(&self) -> Result<Vec<Track>> {
        self.web()?.liked()
    }

    pub fn search_tracks(&self, query: &str, limit: u32) -> Result<Vec<Track>> {
        self.web()?.search_tracks(query, limit)
    }

    pub fn track(&self, id: &str) -> Result<Track> {
        self.web()?.track(id)
    }

    /// Flux audio d'une piste, via librespot (bloquant).
    pub fn stream(&self, id: &str) -> Result<AudioSource> {
        let streamer = self.streamer.as_ref().ok_or(Error::PremiumRequired)?;
        match streamer.open(id) {
            Ok(s) => Ok(AudioSource::Media {
                reader: s.reader,
                len: s.len,
                container: Some(s.container.to_owned()),
            }),
            Err(Error::PremiumRequired) => {
                self.set_playback(PlaybackStatus::PremiumRequired);
                Err(Error::PremiumRequired)
            }
            Err(e) => Err(e),
        }
    }
}

#[async_trait]
impl Provider for Spotify {
    fn id(&self) -> ProviderId {
        ID
    }

    fn auth_modes(&self) -> &'static [AuthMode] {
        AUTH_MODES
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            requires_premium: true,
            requires_login_for_search: true,
            seek: true,
            gapless: false,
            isrc_search: true,
        }
    }

    async fn search(&self, query: &str, kind: Kind) -> Result<Vec<Item>> {
        if kind != Kind::Track {
            return Err(Error::Unsupported("recherche Spotify : pistes seulement"));
        }
        Ok(self
            .search_tracks(query, 10)?
            .into_iter()
            .map(|t| Item::Track {
                track: t.track_ref(),
                meta: t.meta(),
            })
            .collect())
    }

    async fn resolve(&self, track: &TrackRef) -> Result<TrackMeta> {
        // Sans API Web (connexion non officielle) : métadonnées publiques de la piste.
        match self.track(&track.id) {
            Err(Error::NotAuthenticated) => public::track(&track.id),
            other => Ok(other?.meta()),
        }
    }

    async fn open_stream(&self, track: &TrackRef) -> Result<AudioSource> {
        self.stream(&track.id)
    }

    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>> {
        Ok(self
            .playlists()?
            .into_iter()
            .map(|p| PlaylistRef {
                provider: ID,
                id: p.id,
                title: p.title,
                track_count: p.track_count,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_by_default() {
        let s = Spotify::new(None);
        assert!(!s.is_connected());
        assert!(!s.can_stream());
        assert!(matches!(s.playlists(), Err(Error::NotAuthenticated)));
        assert!(matches!(s.stream("x"), Err(Error::PremiumRequired)));
        assert_eq!(redirect_uri(), "http://127.0.0.1:8899/callback");
    }

    #[test]
    fn playback_only_connection_is_not_a_web_account() {
        // Connexion non officielle : lecture de librespot, sans Client ID.
        let s = Spotify::new(Some(Config {
            client_id: String::new(),
            secrets: Secrets {
                web_refresh: String::new(),
                playback: Some(PlaybackCredentials("{}".into())),
            },
            on_refresh: None,
        }));
        assert!(!s.is_connected(), "pas d'API Web");
        assert!(matches!(s.playlists(), Err(Error::NotAuthenticated)));
        assert!(AUTH_MODES.first().is_some_and(|m| m.official));
        assert!(AUTH_MODES.iter().any(|m| !m.official));
    }

    #[test]
    fn nothing_saved_means_disconnected() {
        let s = Spotify::new(Some(Config {
            client_id: String::new(),
            secrets: Secrets {
                web_refresh: String::new(),
                playback: None,
            },
            on_refresh: None,
        }));
        assert!(!s.is_connected() && !s.has_playback());
    }

    #[test]
    fn web_only_account_cannot_stream() {
        let s = Spotify::new(Some(Config {
            client_id: "cid".into(),
            secrets: Secrets {
                web_refresh: "r".into(),
                playback: None,
            },
            on_refresh: None,
        }));
        assert!(s.is_connected());
        assert!(!s.can_stream());
        assert_eq!(s.playback_status(), PlaybackStatus::Unavailable);
    }
}
