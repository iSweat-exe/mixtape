//! What is kept on this device (the same files as the desktop application): liked tracks,
//! listening history, settings and resume position, plus what follows playback.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mixtape_core::{TrackRef, now_ms};
use mixtape_share::{DnsChoice, RelayChoice, Track};
use mixtape_userdata::episodes::{self, Episodes};
use mixtape_userdata::history::{History, Listen, Period, listen_threshold_ms};
use mixtape_userdata::likes::Likes;
use mixtape_userdata::own_devices::OwnDevices;
use mixtape_userdata::podcasts::{Podcasts, Show};
use mixtape_userdata::resume::{self, Resume};
use mixtape_userdata::settings::{NetworkSettings, Settings};
use serde::Serialize;

use crate::browse::show_tile;
use crate::{Controller, Tastes, Tile, TrackDto};

mod own;

/// When nothing was found to follow the last track, it is looked for again after this time.
const RADIO_RETRY: Duration = Duration::from_secs(20);
/// Ticks between two writes of the position: about five seconds at four ticks per second.
const SAVE_TICKS: u32 = 20;
/// Tracks heard or proposed lately, which are not proposed again.
const LATELY: usize = 60;
/// How many favorites are given to find what comes next.
const FAVORITES: usize = 10;
/// How many tracks are added when the queue ends.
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

/// The episode being heard, whose position is written from time to time.
struct Heard {
    track: TrackRef,
    /// Ticks since the file was written.
    ticks: u32,
    unsaved: bool,
}

/// Where an episode was left, for the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeDto {
    /// Service and id: `ytmusic:dQw4`.
    pub key: String,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub done: bool,
}

struct State {
    likes: Likes,
    podcasts: Podcasts,
    episodes: Episodes,
    heard: Option<Heard>,
    history: History,
    settings: Settings,
    /// What the person's other devices are told.
    own: OwnDevices,
    /// Changed here, and not sent yet.
    to_send: bool,
    /// Changed by another device, and not shown yet.
    received: bool,
    listening: Option<Listening>,
    /// The track something must follow, and when that was last asked.
    radio_seed: Option<(TrackRef, Instant)>,
    /// What was proposed since the start, the oldest first.
    proposed: Vec<TrackRef>,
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
    /// Nothing follows this track, the current one: more must be found.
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
        let mut state = State {
            likes: Likes::load(),
            podcasts: Podcasts::load(),
            episodes: Episodes::load(),
            heard: None,
            history: History::load(),
            settings: Settings::load(),
            own: OwnDevices::load(),
            to_send: false,
            received: false,
            listening: None,
            radio_seed: None,
            proposed: Vec::new(),
            saved: None,
            ticks: 0,
        };
        state.observe();
        Self(Mutex::new(state))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> Settings {
        self.state().settings.clone()
    }

    /// Runs `change`, which takes in the profile of another device, then reads the files
    /// again. Nothing of the profile is saved meanwhile.
    pub fn pair<T>(
        &self,
        change: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let mut state = self.state();
        let done = change();
        state.reload();
        if done.is_ok() {
            state.own.start_over(now_secs());
        }
        state.observe();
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
        let before = std::mem::replace(&mut state.settings, next.clone());
        state.changed_settings(&before);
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
        let mut state = self.state();
        let liked = state.likes.toggle(track.clone())?;
        state.changed_like(&track, liked);
        Ok(liked)
    }

    /// Followed podcasts, the last followed first.
    pub fn podcasts(&self) -> Vec<Tile> {
        self.state().podcasts.shows().iter().map(show_tile).collect()
    }

    /// Follows a podcast or stops following it; returns the new state.
    pub fn toggle_podcast(
        &self,
        show: Show,
    ) -> Result<bool, String> {
        let mut state = self.state();
        let followed = state.podcasts.toggle(show.clone())?;
        state.changed_podcast(&show, followed);
        Ok(followed)
    }

    /// These tracks are podcast episodes: they will be resumed where they are left.
    pub fn saw_episodes(
        &self,
        tracks: &[TrackDto],
    ) {
        let tracks: Vec<TrackRef> = tracks.iter().filter_map(TrackDto::to_ref).collect();
        // Not written: they are seen again the next time the page opens.
        let _ = self.state().episodes.saw(&tracks);
    }

    /// Where each episode was left.
    pub fn episodes(&self) -> Vec<EpisodeDto> {
        let state = self.state();
        let dto = |(key, p): (&String, &episodes::Point)| EpisodeDto {
            key: key.clone(),
            position_ms: p.position_ms,
            duration_ms: p.duration_ms,
            done: p.done,
        };
        state.episodes.points().iter().map(dto).collect()
    }

    pub fn resume_point(
        &self,
        track: &TrackRef,
    ) -> Option<Duration> {
        self.state().episodes.resume_point(track)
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
        let mut state = self.state();
        state.history.clear()?;
        state.cleared_history();
        Ok(())
    }

    /// Restores the last session into the controller.
    pub fn resume(
        &self,
        controller: &mut Controller,
    ) {
        controller.configure(self.state().settings.audio.clone());
        let last = resume::load();
        let track = last.track.map(|t| t.0);
        // An episode has its own position, which may come from another device.
        let point = track.as_ref().and_then(|t| self.resume_point(t));
        let position_ms = point.map_or(last.position_ms, |at| at.as_millis() as u64);
        controller.restore(track, position_ms, last.volume);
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
        state.follow_episode(track.as_ref(), playing, position_ms, controller.duration_ms());
        state.ticks += 1;
        if state.ticks >= SAVE_TICKS {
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
        noticed.radio = state.wants_more(controller.last_track(), Instant::now());
        noticed
    }

    /// What helps to choose the next tracks. The favorites change from one time to the next.
    pub fn tastes(&self) -> Tastes {
        let state = self.state();
        let mut lately: Vec<TrackRef> = state.proposed.clone();
        lately.extend(state.history.recent().take(LATELY).map(|l| l.track_ref().clone()));
        let mut favorites: Vec<TrackRef> = state.likes.tracks().to_vec();
        let top = state.history.stats(Period::Month, now_secs(), FAVORITES).top_tracks;
        for listen in state.history.recent() {
            let often = top
                .iter()
                .any(|(title, artist, _)| *title == listen.title && *artist == listen.artist);
            if often && !favorites.iter().any(|t| t.same_track(listen.track_ref())) {
                favorites.push(listen.track_ref().clone());
            }
        }
        if !favorites.is_empty() {
            let start = now_secs() as usize % favorites.len();
            favorites.rotate_left(start);
            favorites.truncate(FAVORITES);
        }
        Tastes { favorites, lately }
    }

    /// These tracks were added after the queue: others will be proposed next time.
    pub fn proposed(
        &self,
        tracks: &[TrackRef],
    ) {
        let mut state = self.state();
        state.proposed.extend_from_slice(tracks);
        let extra = state.proposed.len().saturating_sub(LATELY);
        state.proposed.drain(..extra);
    }
}

impl State {
    /// Reads the lists of the profile again.
    fn reload(&mut self) {
        self.likes = Likes::load();
        self.podcasts = Podcasts::load();
        self.episodes = Episodes::load();
        self.heard = None;
        self.history = History::load();
        self.settings = Settings::load();
    }

    /// `last` is the current track when nothing follows it. Asked at once, then again from
    /// time to time as long as nothing was found.
    fn wants_more(
        &mut self,
        last: Option<&TrackRef>,
        now: Instant,
    ) -> Option<TrackRef> {
        let Some(last) = last.filter(|_| self.settings.audio.radio) else {
            self.radio_seed = None;
            return None;
        };
        if self.radio_seed.as_ref().is_some_and(|(seed, at)| {
            seed.same_track(last) && now.saturating_duration_since(*at) < RADIO_RETRY
        }) {
            return None;
        }
        self.radio_seed = Some((last.clone(), now));
        Some(last.clone())
    }

    /// Keeps the position of an episode: written about every five seconds, then when it is
    /// paused or left.
    fn follow_episode(
        &mut self,
        track: Option<&TrackRef>,
        playing: bool,
        position_ms: u64,
        duration_ms: Option<u64>,
    ) {
        let same = match (&self.heard, track) {
            (Some(h), Some(t)) => h.track.same_track(t),
            _ => false,
        };
        if !same {
            self.to_send |= self.heard.as_ref().is_some_and(|h| h.unsaved);
            self.write_episodes();
            self.heard = track.map(|t| Heard { track: t.clone(), ticks: 0, unsaved: false });
        }
        let Some(heard) = &mut self.heard else { return };
        if playing {
            heard.unsaved |= self.episodes.heard(&heard.track, position_ms, duration_ms, now_ms());
            heard.ticks += 1;
        }
        if !playing || heard.ticks >= SAVE_TICKS {
            // Paused: it may go on elsewhere.
            self.to_send |= !playing && heard.unsaved;
            self.write_episodes();
        }
    }

    fn write_episodes(&mut self) {
        let Some(heard) = self.heard.as_mut().filter(|h| h.unsaved) else { return };
        heard.ticks = 0;
        // A full disk must not stop the sound: it is tried again five seconds later.
        heard.unsaved = self.episodes.save().is_err();
    }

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
            self.to_send |= self.history.record(listen.clone()).is_ok();
        }
        noticed.listened = Some(listen);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use mixtape_core::ProviderId;

    use super::*;

    pub(super) fn state() -> State {
        State {
            likes: Likes::default(),
            podcasts: Podcasts::default(),
            episodes: Episodes::default(),
            heard: None,
            history: History::default(),
            settings: Settings::default(),
            own: OwnDevices::default(),
            to_send: false,
            received: false,
            listening: None,
            radio_seed: None,
            proposed: Vec::new(),
            saved: None,
            ticks: 0,
        }
    }

    #[test]
    fn the_position_of_an_episode_outlives_a_change_of_track() {
        let mut state = state();
        let (episode, song) =
            (TrackRef::new(ProviderId::YtMusic, "e"), TrackRef::new(ProviderId::YtMusic, "s"));
        state.episodes.saw([&episode]).unwrap();
        let hour = Some(3_600_000);
        state.follow_episode(Some(&episode), true, 900_000, hour);
        state.follow_episode(Some(&song), true, 60_000, Some(200_000));
        assert_eq!(state.episodes.resume_point(&episode), Some(Duration::from_secs(900)));
        assert_eq!(state.episodes.resume_point(&song), None);
        // Taken up again: the output says zero until it has moved there.
        state.follow_episode(Some(&episode), true, 0, hour);
        assert_eq!(state.episodes.resume_point(&episode), Some(Duration::from_secs(900)));
        state.follow_episode(Some(&episode), true, 901_000, hour);
        assert!(state.heard.as_ref().unwrap().unsaved);
        state.follow_episode(Some(&episode), false, 901_000, hour);
        assert!(!state.heard.as_ref().unwrap().unsaved, "a pause is written at once");
    }

    #[test]
    fn more_is_asked_at_once_then_again_until_something_follows() {
        let mut state = state();
        let (a, b) =
            (TrackRef::new(ProviderId::YtMusic, "a"), TrackRef::new(ProviderId::YtMusic, "b"));
        let start = Instant::now();
        assert_eq!(state.wants_more(Some(&a), start), Some(a.clone()));
        assert_eq!(state.wants_more(Some(&a), start + Duration::from_secs(1)), None);
        assert_eq!(state.wants_more(Some(&a), start + RADIO_RETRY), Some(a.clone()));
        // Another last track does not wait.
        assert_eq!(state.wants_more(Some(&b), start + RADIO_RETRY), Some(b.clone()));
        // Something followed, then was removed.
        assert_eq!(state.wants_more(None, start + RADIO_RETRY), None);
        assert_eq!(state.wants_more(Some(&b), start + RADIO_RETRY), Some(b));
        state.settings.audio.radio = false;
        assert_eq!(state.wants_more(Some(&a), start + RADIO_RETRY * 9), None);
    }
}
