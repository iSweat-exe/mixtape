//! Last.fm: the account (the person brings their own Last.fm application) and what is told
//! to it while music plays.

use std::sync::Mutex;

use mixtape_core::TrackRef;
use mixtape_desktop::lastfm::{Credentials, Outcome, Scrobble, Scrobbler, authenticate};
use mixtape_engine::Listen;
use mixtape_userdata::settings::{
    LASTFM_SESSION, LASTFM_SHARED, LastfmSettings, Settings, load_chunked, store_chunked,
};
use serde::Serialize;
use tauri::State;

use crate::core::Core;
use crate::data::blocking;

fn credentials(settings: &Settings) -> Option<Credentials> {
    if !settings.lastfm.enabled || settings.lastfm.api_key.trim().is_empty() {
        return None;
    }
    Some(Credentials {
        api_key: settings.lastfm.api_key.trim().to_owned(),
        shared_secret: load_chunked(LASTFM_SHARED)?,
        session_key: load_chunked(LASTFM_SESSION)?,
    })
}

/// The scrobbling thread, started only once an account is connected.
#[derive(Default)]
pub struct Lastfm(Mutex<Option<Scrobbler>>);

impl Lastfm {
    pub fn apply(
        &self,
        settings: &Settings,
    ) {
        let credentials = credentials(settings);
        let mut scrobbler = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match scrobbler.as_ref() {
            Some(s) => s.reconfigure(credentials),
            None if credentials.is_some() => *scrobbler = Scrobbler::start(credentials),
            None => {}
        }
    }

    fn with(
        &self,
        send: impl FnOnce(&Scrobbler),
    ) {
        if let Some(s) = self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            send(s);
        }
    }

    /// A track starts being heard.
    pub fn now_playing(
        &self,
        track: &TrackRef,
        at: u64,
    ) {
        let title = track.title.clone();
        let artist = track.artist.clone();
        if let Some((title, artist)) = title.zip(artist) {
            let duration_secs = track.duration_ms.map(|ms| ms / 1000);
            self.with(|s| {
                s.now_playing(Scrobble {
                    artist,
                    title,
                    album: None,
                    duration_secs,
                    timestamp: at,
                });
            });
        }
    }

    /// A track was heard long enough to count.
    pub fn listened(
        &self,
        listen: &Listen,
    ) {
        if listen.title.is_empty() || listen.artist.is_empty() {
            return;
        }
        self.with(|s| {
            s.scrobble(Scrobble {
                artist: listen.artist.clone(),
                title: listen.title.clone(),
                album: None,
                duration_secs: listen.track_ref().duration_ms.map(|ms| ms / 1000),
                timestamp: listen.at,
            });
        });
    }

    /// `true` when Last.fm refused the session: the account is to be connected again.
    pub fn session_lost(&self) -> bool {
        let mut lost = false;
        self.with(|s| {
            while let Some(outcome) = s.outcome() {
                lost |= outcome == Outcome::SessionLost;
            }
        });
        lost
    }

    /// Forgets the account.
    pub fn forget(&self) {
        // Best effort: an entry left in the vault is replaced at the next connection.
        let _ = store_chunked(LASTFM_SESSION, None);
        let _ = store_chunked(LASTFM_SHARED, None);
        self.with(|s| s.reconfigure(None));
    }
}

#[derive(Serialize)]
pub struct LastfmStatus {
    connected: bool,
    username: String,
    /// The shared secret is already kept: it does not have to be typed again.
    has_secret: bool,
}

#[tauri::command]
pub fn lastfm_status(core: State<'_, Core>) -> Result<LastfmStatus, String> {
    let settings = core.get()?.desk.settings();
    Ok(LastfmStatus {
        connected: credentials(&settings).is_some(),
        username: settings.lastfm.username,
        has_secret: load_chunked(LASTFM_SHARED).is_some(),
    })
}

/// The password is sent to Last.fm once, to obtain a session key, and never kept.
#[tauri::command]
pub async fn lastfm_connect(
    core: State<'_, Core>,
    api_key: String,
    shared_secret: String,
    username: String,
    password: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || {
        let api_key = api_key.trim().to_owned();
        let shared = match shared_secret.trim() {
            "" => load_chunked(LASTFM_SHARED).unwrap_or_default(),
            typed => typed.to_owned(),
        };
        if api_key.is_empty() || shared.is_empty() || username.trim().is_empty() {
            return Err("fill in every field".to_owned());
        }
        let session = authenticate(&api_key, &shared, username.trim(), &password)?;
        store_chunked(LASTFM_SHARED, Some(&shared))?;
        store_chunked(LASTFM_SESSION, Some(&session.key))?;
        let settings = running.desk.update_settings(|s| {
            s.lastfm = LastfmSettings { enabled: true, api_key, username: session.username };
        })?;
        running.lastfm.apply(&settings);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn lastfm_disconnect(core: State<'_, Core>) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || {
        running.lastfm.forget();
        running
            .desk
            .update_settings(|s| s.lastfm = LastfmSettings::default())
            .map(|_| ())
    })
    .await
}
