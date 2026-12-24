//! What is kept on this device (the same files as the desktop application): liked tracks,
//! listening history, settings and resume position, plus what follows playback.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mixtape_core::TrackRef;
use mixtape_share::{DnsChoice, RelayChoice, Track};
use mixtape_userdata::history::{History, Listen, Period, listen_threshold_ms};
use mixtape_userdata::likes::Likes;
use mixtape_userdata::resume::{self, Resume};
use mixtape_userdata::settings::{NetworkSettings, Settings};
use serde::Serialize;

use crate::{Controller, TrackDto};

/// How long before the end of the last track the radio looks for more, and how many.
const RADIO_LEAD: Duration = Duration::from_secs(45);
pub const RADIO_BATCH: usize = 10;
/// The network settings from what was typed: empty for the defaults, `off` to disable.
pub fn network_from_input(
    relays: &str,
    dns: &str,
    pseudo: &str,
) -> Result<NetworkSettings, String> {
    Ok(NetworkSettings {
        relay: RelayChoice::parse(relays).map_err(|e| e.to_string())?,
        dns: DnsChoice::parse(dns).map_err(|e| e.to_string())?,
        pseudo: pseudo.trim().to_owned(),
        offline: false,
    })
}

/// Listens shown on the history page.
const RECENT: usize = 100;

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The listen being counted.
struct Listening {
    track: TrackRef,
    started_at: u64,
    played: Duration,
    last: Instant,
    counted: bool,
}

struct State {
    likes: Likes,
    history: History,
    settings: Settings,
    listening: Option<Listening>,
    radio_seed: Option<TrackRef>,
    saved: Option<Resume>,
    ticks: u32,
}

pub struct Desk(Mutex<State>);

impl std::fmt::Debug for Desk {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("Desk")
    }
}

/// What the last tick noticed about playback.
#[derive(Debug, Default)]
pub struct Follow {
    /// The radio must now be started from this track (once per track).
    pub radio: Option<TrackRef>,
    /// A track starts being heard, at this time (seconds since the Unix epoch).
    pub started: Option<(TrackRef, u64)>,
    /// A track has been heard long enough to count.
    pub listened: Option<Listen>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub track: TrackDto,
    /// Seconds since the Unix epoch.
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ranked {
    pub name: String,
    pub detail: String,
    pub listens: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub listens: usize,
    pub minutes: u64,
    pub distinct_tracks: usize,
    pub top_artists: Vec<Ranked>,
    pub top_tracks: Vec<Ranked>,
    pub recent: Vec<Entry>,
}

fn entry(l: &Listen) -> Entry {
    let mut track = TrackDto::from(l.track_ref());
    track.title.clone_from(&l.title);
    track.artist.clone_from(&l.artist);
    Entry { track, at: l.at }
}

impl Default for Desk {
    fn default() -> Self {
        Self::load()
    }
}

impl Desk {
    /// Reads the files of the active profile.
    pub fn load() -> Self {
        Self(Mutex::new(State {
            likes: Likes::load(),
            history: History::load(),
            settings: Settings::load(),
            listening: None,
            radio_seed: None,
            saved: None,
            ticks: 0,
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> Settings {
        self.state().settings.clone()
    }

    /// Runs `change`, which rewrites the files of the profile, then reads them again. Nothing
    /// of the profile is saved meanwhile.
    pub fn rewrite<T>(
        &self,
        change: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let mut state = self.state();
        let done = change();
        state.likes = Likes::load();
        state.history = History::load();
        state.settings = Settings::load();
        done
    }

    /// Changes the settings and saves them; unchanged if saving fails.
    pub fn update_settings(
        &self,
        change: impl FnOnce(&mut Settings),
    ) -> Result<Settings, String> {
        let mut state = self.state();
        let mut next = state.settings.clone();
        change(&mut next);
        next.save()?;
        state.settings = next.clone();
        Ok(next)
    }

    pub fn likes(&self) -> Vec<TrackDto> {
        self.state().likes.tracks().iter().map(TrackDto::from).collect()
    }

    pub fn toggle_like(
        &self,
        track: &TrackDto,
    ) -> Result<bool, String> {
        let track = track.to_ref().ok_or("unknown service")?;
        self.state().likes.toggle(track)
    }

    pub fn history(
        &self,
        period: &str,
    ) -> HistoryPage {
        let period = match period {
            "week" => Period::Week,
            "all" => Period::All,
            _ => Period::Month,
        };
        let state = self.state();
        let stats = state.history.stats(period, now_secs(), 10);
        HistoryPage {
            listens: stats.listens,
            minutes: stats.total_ms / 60_000,
            distinct_tracks: stats.distinct_tracks,
            top_artists: stats
                .top_artists
                .into_iter()
                .map(|(name, listens, _)| Ranked { name, detail: String::new(), listens })
                .collect(),
            top_tracks: stats
                .top_tracks
                .into_iter()
                .map(|(name, detail, listens)| Ranked { name, detail, listens })
                .collect(),
            recent: state.history.recent().take(RECENT).map(entry).collect(),
        }
    }

    pub fn clear_history(&self) -> Result<(), String> {
        self.state().history.clear()
    }

    /// Restores the last session into the controller.
    pub fn resume(
        &self,
        controller: &mut Controller,
    ) {
        controller.configure(self.state().settings.audio.clone());
        let last = resume::load();
        controller.restore(last.track.map(|t| t.0), last.position_ms, last.volume);
    }

    /// To call at every tick: counts listens and saves the resume position.
    pub fn follow(
        &self,
        controller: &Controller,
    ) -> Follow {
        let mut state = self.state();
        let track = controller.current_track().cloned();
        let playing = controller.is_playing();
        let position_ms = controller.position().as_millis() as u64;
        let mut noticed = Follow::default();
        state.count(track.as_ref(), playing, position_ms, Instant::now(), &mut noticed);
        // About every five seconds at four ticks per second.
        state.ticks += 1;
        if state.ticks >= 20 {
            state.ticks = 0;
            let now = Resume {
                volume: controller.volume(),
                position_ms: controller.position().as_millis() as u64,
                track: track.map(Track),
            };
            if state.saved.as_ref() != Some(&now) {
                resume::save(&now);
                state.saved = Some(now);
            }
        }
        if state.settings.audio.radio
            && let Some(seed) = controller.radio_seed(RADIO_LEAD)
            && state.radio_seed.as_ref() != Some(&seed)
        {
            state.radio_seed = Some(seed.clone());
            noticed.radio = Some(seed);
        }
        noticed
    }
}

impl State {
    fn count(
        &mut self,
        track: Option<&TrackRef>,
        playing: bool,
        position_ms: u64,
        now: Instant,
        noticed: &mut Follow,
    ) {
        let Some(track) = track.filter(|_| playing) else {
            if let Some(l) = &mut self.listening {
                l.last = now;
            }
            return;
        };
        // The same track starting over (repeat) is a new listen.
        let restarted = self.listening.as_ref().is_some_and(|l| {
            l.counted && position_ms < 3_000 && l.played.as_millis() as u64 > position_ms + 20_000
        });
        if restarted || self.listening.as_ref().is_none_or(|l| !l.track.same_track(track)) {
            noticed.started = Some((track.clone(), now_secs()));
            self.listening = Some(Listening {
                track: track.clone(),
                started_at: now_secs(),
                played: Duration::ZERO,
                last: now,
                counted: false,
            });
        }
        let Some(l) = &mut self.listening else { return };
        // A long gap (suspended computer) is not listening time.
        let gap = now.saturating_duration_since(l.last);
        if gap <= Duration::from_secs(2) {
            l.played += gap;
        }
        l.last = now;
        let played_ms = l.played.as_millis() as u64;
        if l.counted || played_ms < listen_threshold_ms(track.duration_ms.map(u64::from)) {
            return;
        }
        l.counted = true;
        let listen = Listen::new(
            track.clone(),
            track.title.clone().unwrap_or_default(),
            track.artist.clone().unwrap_or_default(),
            l.started_at,
            played_ms,
        );
        if self.settings.system.history {
            // A full disk must not stop the music.
            let _ = self.history.record(listen.clone());
        }
        noticed.listened = Some(listen);
    }
}
