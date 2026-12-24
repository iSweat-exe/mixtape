//! YouTube Music in the UI: fallback between services (with confirmation of
//! uncertain matches), Artist and Album pages, account library, Google sign-in.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::matching::{self, Candidate, Match};
use mixtape_provider_ytmusic::{AlbumPage, ArtistPage, Library, Song, YtMusic};
use mixtape_ui::components::{
    Banner, Button, ButtonSize, ButtonVariant, Cover, Tone, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use crate::library::placeholder;
use crate::shell::search::RemoteTrack;
use crate::shell::{AppShell, Screen};

mod account;
mod fallback;
mod home;
mod pages;

/// Score from which the SoundCloud equivalent of a track refused by YouTube is
/// played without asking (title and artist almost identical).
const CLOSE_MATCH: f32 = 0.8;

/// Content loaded in the background.
#[derive(Debug, Clone)]
pub enum View<T> {
    Loading,
    Ready(T),
    Failed(String),
}

/// Artist and Album pages, and the account library.
#[derive(Debug, Default)]
pub struct BrowseState {
    pub artist: Option<View<ArtistPage>>,
    pub album: Option<View<AlbumPage>>,
    pub library: Option<View<Library>>,
    /// Recommendations shown on the home page.
    pub home: Option<View<home::HomeFeed>>,
    /// The recommendations are unfolded and load further pages while scrolling.
    home_expanded: bool,
    /// Scroll position of the central area.
    pub scroll: ScrollHandle,
    /// Screen we came from, for the Back button.
    pub back: Vec<Screen>,
    generation: u64,
    pub signing_in: bool,
    /// Result of the last sign-in: (success, message).
    pub account_message: Option<(bool, String)>,
}

/// Where the rest of the queue comes from (e.g. "Up next · Random Access Memories").
#[derive(Debug, Clone)]
pub struct QueueContext {
    pub title: String,
    /// Page to reopen from the queue.
    pub open: Option<OpenTarget>,
}

#[derive(Debug, Clone)]
pub enum OpenTarget {
    Artist(String),
    Album(String),
    SpotifyPlaylist(String),
}

/// Uncertain match waiting for the user's decision.
#[derive(Debug, Clone)]
pub struct PendingMatch {
    pub original: TrackRef,
    pub options: Vec<(Candidate, f32)>,
    pub index: usize,
    pub autoplay: bool,
}

impl RemoteTrack {
    pub fn from_song(s: &Song) -> Self {
        let (monogram, color) = placeholder(&s.title, &s.video_id);
        Self {
            provider: ProviderId::YtMusic,
            id: s.video_id.clone(),
            title: s.title.clone(),
            artist: s.artist(),
            album: s.album.as_ref().map(|a| a.title.clone()),
            duration_ms: u64::from(s.duration_ms.unwrap_or(0)),
            artwork_url: s.thumbnail.clone(),
            monogram,
            color,
            playable: true,
            artist_id: s.artists.iter().find_map(|a| a.id.clone()),
            album_id: s.album.as_ref().map(|a| a.id.clone()),
            isrc: None,
        }
    }

    pub fn from_meta(
        track: &TrackRef,
        meta: &mixtape_core::TrackMeta,
    ) -> Self {
        let (monogram, color) = placeholder(&meta.title, &track.id);
        Self {
            provider: track.provider,
            id: track.id.clone(),
            title: meta.title.clone(),
            artist: meta.artists.join(", "),
            album: meta.album.clone(),
            duration_ms: u64::from(meta.duration_ms.unwrap_or(0)),
            artwork_url: meta.artwork_url.clone().or_else(|| track.artwork_url.clone()),
            monogram,
            color,
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: meta.isrc.clone(),
        }
    }
}

/// Runs the login window in a subprocess and reads the cookies.
fn run_login(title: &str) -> Result<Option<mixtape_provider_ytmusic::Cookies>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .args(["--ytmusic-login", "--title", title])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut out);
    }
    let _ = child.wait();
    Ok(out
        .lines()
        .find_map(|l| l.strip_prefix(mixtape_provider_ytmusic::login::OUTPUT_PREFIX))
        .map(|c| mixtape_provider_ytmusic::Cookies(c.trim().to_owned()))
        .filter(mixtape_provider_ytmusic::Cookies::is_valid))
}

impl AppShell {
    pub(in crate::shell) fn catalog_songs(
        &mut self,
        songs: &[Song],
        cx: &mut Context<Self>,
    ) -> Vec<String> {
        let mut ids = Vec::with_capacity(songs.len());
        for s in songs {
            let track = RemoteTrack::from_song(s);
            if let Some(url) = track.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            ids.push(track.id.clone());
            self.services.catalog.insert(track.id.clone(), track);
        }
        ids
    }

    /// Can this service's tracks be played directly?
    pub(in crate::shell) fn provider_usable(
        &self,
        provider: ProviderId,
    ) -> bool {
        match provider {
            ProviderId::YtMusic | ProviderId::Local => true,
            ProviderId::SoundCloud => self.services.soundcloud.is_configured(),
            // Premium account signed in to librespot; otherwise, fallback.
            ProviderId::Spotify => self.services.spotify.can_stream(),
            // No readable stream (Deezer) or not wired up yet: their tracks go through
            // the fallback.
            ProviderId::AppleMusic | ProviderId::Deezer | ProviderId::Tidal => false,
        }
    }

    /// Plays a YouTube Music track (the track itself, or an equivalent of another).
    pub(in crate::shell) fn load_ytmusic(
        &mut self,
        video_id: String,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        let yt = self.services.ytmusic.clone();
        // YouTube sometimes refuses every stream (anti-bot, too many requests, SABR-only
        // streams): the same track on SoundCloud, if configured.
        let soundcloud = self
            .provider_usable(ProviderId::SoundCloud)
            .then(|| self.services.soundcloud.clone());
        let mut want = TrackRef::new(ProviderId::YtMusic, video_id.clone());
        if let Some(r) = self.services.catalog.get(&video_id) {
            want.title = Some(r.title.clone());
            want.artist = Some(r.artist.clone());
            want.duration_ms = u32::try_from(r.duration_ms).ok().filter(|d| *d > 0);
            want.isrc = r.isrc.clone();
        }
        self.resolve_and_load(generation, autoplay, cx, move || {
            let err = match yt.stream(&video_id) {
                Ok(source) => return Ok(source),
                Err(e) => e.to_string(),
            };
            let Some(sc) = soundcloud.filter(|_| want.title.is_some()) else {
                return Err(err);
            };
            // YouTube already refused: a very close match (title and artist, similar
            // duration) is better than nothing at all.
            let found =
                match futures::executor::block_on(matching::find_equivalent(sc.as_ref(), &want)) {
                    Ok(Match::Certain(c)) => Some(*c),
                    Ok(Match::Uncertain(options)) => options
                        .into_iter()
                        .next()
                        .filter(|(_, score)| *score >= CLOSE_MATCH)
                        .map(|(c, _)| c),
                    _ => None,
                };
            match found {
                Some(c) => c
                    .track
                    .id
                    .parse::<u64>()
                    .map_err(|_| err.clone())
                    .and_then(|id| sc.stream(id).map_err(|_| err.clone())),
                None => Err(err),
            }
        });
    }
}
