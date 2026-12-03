//! Counts what is really listened to: feeds the history, and later the scrobbles.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use mixtape_audio::PlaybackState;
use mixtape_core::TrackRef;
use mixtape_ui::gpui::*;
use mixtape_userdata::history::{Listen, listen_threshold_ms};

use crate::shell::AppShell;

/// Follows the track being played and tells when it counts as listened.
#[derive(Debug, Clone)]
pub(in crate::shell) struct ListenTracker {
    pub track: TrackRef,
    /// When the track started, in seconds since the Unix epoch.
    pub started_at: u64,
    pub played_ms: u64,
    pub counted: bool,
    threshold_ms: u64,
    last: Option<Instant>,
}

impl ListenTracker {
    pub fn new(
        track: TrackRef,
        started_at: u64,
        duration_ms: Option<u64>,
    ) -> Self {
        Self {
            track,
            started_at,
            played_ms: 0,
            counted: false,
            threshold_ms: listen_threshold_ms(duration_ms),
            last: None,
        }
    }

    /// Adds the time played since the last call; `true` at the moment the track counts.
    pub fn advance(
        &mut self,
        playing: bool,
        now: Instant,
    ) -> bool {
        let before = self.last.replace(now);
        if !playing {
            return false;
        }
        // A long gap (suspended computer, frozen UI) is not listening time.
        if let Some(before) = before {
            let gap = now.saturating_duration_since(before).as_millis() as u64;
            if gap <= 2_000 {
                self.played_ms += gap;
            }
        }
        if !self.counted && self.played_ms >= self.threshold_ms {
            self.counted = true;
            return true;
        }
        false
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl AppShell {
    /// Called by every tick: keeps the tracker on the current track and records the listen.
    pub(in crate::shell) fn listening_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(track) = self.queue.current().cloned() else {
            self.listens.listening = None;
            return;
        };
        let Some(status) = self.playback.status.as_ref() else {
            return;
        };
        let playing = status.state == PlaybackState::Playing && self.playback.resolving.is_none();
        let position_ms = status.position.as_millis() as u64;
        let duration_ms = status.duration.map(|d| d.as_millis() as u64);
        // Another track, or the same one starting over (repeat): a new listen.
        let restarted = self.listens.listening.as_ref().is_some_and(|l| {
            l.counted && position_ms < 3_000 && l.played_ms > position_ms + 20_000
        });
        if restarted || self.listens.listening.as_ref().is_none_or(|l| !l.track.same_track(&track))
        {
            // A track resumed at launch, while paused, is not a listen yet.
            if !playing {
                self.listens.listening = None;
                return;
            }
            let display = self.display(&track);
            let duration = duration_ms.or_else(|| display.as_ref().map(|d| d.duration_ms));
            self.listens.listening = Some(ListenTracker::new(track.clone(), unix_now(), duration));
            self.now_playing_started(&track, cx);
        }
        let Some(tracker) = self.listens.listening.as_mut() else {
            return;
        };
        if !tracker.advance(playing, Instant::now()) {
            return;
        }
        let (started_at, played_ms) = (tracker.started_at, tracker.played_ms);
        let Some(display) = self.display(&track) else {
            return;
        };
        let listen = Listen::new(
            track.clone(),
            display.title.clone(),
            display.artist.clone(),
            started_at,
            played_ms,
        );
        self.track_listened(&listen, cx);
        if self.settings.system.history
            && let Err(e) = self.listens.listen_history.record(listen)
        {
            tracing::warn!("history not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use mixtape_core::ProviderId;

    use super::ListenTracker;

    fn tracker(duration_ms: u64) -> ListenTracker {
        ListenTracker::new(TrackRef::new(ProviderId::YtMusic, "a"), 0, Some(duration_ms))
    }

    use mixtape_core::TrackRef;

    #[test]
    fn counts_after_half_of_the_track() {
        let mut t = tracker(100_000);
        let start = Instant::now();
        // Threshold: 50 s, but never below 30 s.
        let mut counted_at = None;
        for s in 0..=60u64 {
            if t.advance(true, start + Duration::from_secs(s)) {
                counted_at = Some(s);
            }
        }
        assert_eq!(counted_at, Some(50));
        assert!(t.counted);
    }

    #[test]
    fn pause_and_gaps_are_not_listening_time() {
        let mut t = tracker(60_000);
        let start = Instant::now();
        t.advance(true, start);
        // Ten minutes asleep between two reads: nothing is added.
        t.advance(true, start + Duration::from_secs(600));
        assert_eq!(t.played_ms, 0);
        t.advance(false, start + Duration::from_secs(601));
        t.advance(false, start + Duration::from_secs(602));
        assert_eq!(t.played_ms, 0, "paused");
        t.advance(true, start + Duration::from_secs(602));
        t.advance(true, start + Duration::from_millis(602_500));
        assert_eq!(t.played_ms, 500);
    }

    #[test]
    fn counts_only_once() {
        let mut t = tracker(30_000);
        let start = Instant::now();
        let hits = (0..=40u64).filter(|s| t.advance(true, start + Duration::from_secs(*s))).count();
        assert_eq!(hits, 1);
    }
}
