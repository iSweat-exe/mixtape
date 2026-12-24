//! The Spotify account: sign-in, what is in its library, and the secrets kept for it in the
//! system vault. Playback needs librespot (the `spotify-playback` feature, computers only);
//! elsewhere Spotify tracks go through the cross-service fallback.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use mixtape_provider::Error;
use mixtape_provider_spotify::{Config, PlaybackCredentials, PlaybackStatus, Secrets, Spotify};
use mixtape_userdata::settings::{
    SPOTIFY_PLAYBACK, SPOTIFY_WEB, Settings, SpotifyMode, load_chunked, store_chunked,
};
use serde::Serialize;

use crate::{Page, Services, TrackDto};

/// Whether this build plays Spotify itself (and offers the sign-in without a Client ID).
pub const SPOTIFY_PLAYS: bool = cfg!(feature = "spotify-playback");

fn load_secrets() -> Option<Secrets> {
    // Unofficial sign-in: playback only, no Web API token.
    let web_refresh = load_chunked(SPOTIFY_WEB).unwrap_or_default();
    let playback = load_chunked(SPOTIFY_PLAYBACK).map(PlaybackCredentials);
    (!web_refresh.is_empty() || playback.is_some()).then_some(Secrets { web_refresh, playback })
}

fn store_secrets(secrets: Option<&Secrets>) -> Result<(), String> {
    store_chunked(SPOTIFY_WEB, secrets.map(|s| s.web_refresh.as_str()))?;
    store_chunked(SPOTIFY_PLAYBACK, secrets.and_then(|s| s.playback.as_ref()).map(|p| p.0.as_str()))
}

/// The provider as the settings and the vault describe it.
pub(crate) fn open(settings: &Settings) -> Spotify {
    let client_id = match settings.spotify.mode {
        SpotifyMode::Official => settings.spotify.client_id.trim().to_owned(),
        // No Web API: no Client ID.
        SpotifyMode::Unofficial => String::new(),
    };
    if settings.spotify.mode == SpotifyMode::Official && client_id.is_empty() {
        return Spotify::disconnected();
    }
    let Some(secrets) = load_secrets() else {
        return Spotify::disconnected();
    };
    Spotify::new(Some(Config {
        client_id,
        secrets,
        // Spotify may rotate the refresh token: keep the new one.
        on_refresh: Some(Arc::new(|token: &str| {
            let _ = store_chunked(SPOTIFY_WEB, Some(token));
        })),
    }))
}

/// What the Accounts screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyStatus {
    /// Library and search are available (official sign-in).
    pub connected: bool,
    /// Signed in, with the library or for playback only.
    pub signed_in: bool,
    pub name: Option<String>,
    /// `ready`, `premium` (a Premium account is needed), `unavailable` or `failed`.
    pub playback: &'static str,
    pub error: Option<String>,
    /// This build plays Spotify itself and offers the sign-in without a Client ID.
    pub can_play: bool,
    /// Address to register in the person's Spotify application.
    pub redirect_uri: String,
}

fn explain(e: Error) -> String {
    match e {
        Error::NotAuthenticated => "the Spotify session expired: sign in again".into(),
        e => e.to_string(),
    }
}

/// Signs in, then keeps what Spotify handed back. Blocking; `cancel` stops the wait.
pub fn spotify_sign_in(
    mode: SpotifyMode,
    client_id: &str,
    cancel: &AtomicBool,
    open_url: mixtape_provider_spotify::OpenUrl<'_>,
) -> Result<(), String> {
    let secrets = match mode {
        SpotifyMode::Official => {
            mixtape_provider_spotify::login_with(client_id, cancel, open_url)
                .map_err(|e| e.to_string())?
                .secrets
        }
        SpotifyMode::Unofficial => unofficial(cancel)?,
    };
    store_secrets(Some(&secrets))
}

#[cfg(feature = "spotify-playback")]
fn unofficial(cancel: &AtomicBool) -> Result<Secrets, String> {
    let outcome = mixtape_provider_spotify::login_playback(cancel).map_err(|e| e.to_string())?;
    if outcome.credentials.is_none() {
        return Err("Spotify Premium is required".into());
    }
    Ok(Secrets { web_refresh: String::new(), playback: outcome.credentials })
}

#[cfg(not(feature = "spotify-playback"))]
fn unofficial(_cancel: &AtomicBool) -> Result<Secrets, String> {
    Err("the sign-in without a Client ID is only available on a computer".into())
}

pub fn spotify_sign_out() -> Result<(), String> {
    store_secrets(None)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyPlaylistDto {
    pub id: String,
    pub title: String,
    pub owner: String,
    pub image: Option<String>,
    pub track_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct SpotifyLibrary {
    pub playlists: Vec<SpotifyPlaylistDto>,
    pub liked: Vec<TrackDto>,
}

fn track_dto(track: &mixtape_provider_spotify::Track) -> TrackDto {
    TrackDto::from(&track.track_ref())
}

impl Services {
    /// Asks Spotify who is signed in and opens the playback session. Blocking.
    pub fn spotify_status(&self) -> SpotifyStatus {
        let spotify = &self.spotify;
        let connected = spotify.is_connected();
        let mut error = None;
        let name =
            connected.then(|| spotify.account().map_err(explain)).and_then(
                |account| match account {
                    Ok(account) => Some(account.name),
                    Err(e) => {
                        error = Some(e);
                        None
                    }
                },
            );
        spotify.warm_up();
        let playback = match spotify.playback_status() {
            PlaybackStatus::Ready => "ready",
            PlaybackStatus::PremiumRequired => "premium",
            PlaybackStatus::Unavailable => "unavailable",
            PlaybackStatus::Failed(e) => {
                error.get_or_insert(e);
                "failed"
            }
        };
        SpotifyStatus {
            connected,
            signed_in: connected || spotify.has_playback(),
            name,
            playback,
            error,
            can_play: SPOTIFY_PLAYS,
            redirect_uri: mixtape_provider_spotify::redirect_uri(),
        }
    }

    /// Playlists and liked tracks; empty without the Web API.
    pub fn spotify_library(&self) -> Result<SpotifyLibrary, String> {
        if !self.spotify.is_connected() {
            return Ok(SpotifyLibrary::default());
        }
        let playlists = self.spotify.playlists().map_err(explain)?;
        let liked = self.spotify.liked().map_err(explain)?;
        Ok(SpotifyLibrary {
            playlists: playlists
                .into_iter()
                .map(|p| SpotifyPlaylistDto {
                    id: p.id,
                    title: p.title,
                    owner: p.owner,
                    image: p.image,
                    track_count: p.track_count,
                })
                .collect(),
            liked: liked.iter().map(track_dto).collect(),
        })
    }

    pub fn spotify_playlist(
        &self,
        id: &str,
    ) -> Result<Page, String> {
        let page = self.spotify.playlist(id).map_err(explain)?;
        Ok(Page {
            title: page.playlist.title,
            subtitle: page.playlist.owner,
            image: page.playlist.image,
            tracks: page.tracks.iter().map(track_dto).collect(),
            albums: Vec::new(),
        })
    }
}
