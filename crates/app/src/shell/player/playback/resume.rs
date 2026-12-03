//! Playback resume across launches.

use super::*;

impl AppShell {
    /// Requeues the last played track, loaded paused; the position is applied once the stream
    /// is open (see [`Self::apply_resume_position`]).
    pub(super) fn restore_session(
        &mut self,
        saved: crate::resume::Resume,
        cx: &mut Context<Self>,
    ) {
        self.resume.resume_saved = Some(saved.clone());
        let Some(mixtape_p2p::Track(track)) = saved.track else {
            return;
        };
        if self.queue.current().is_some() || !track.provider.is_shareable() {
            return;
        }
        self.ensure_catalog(&track);
        self.queue.add_to_queue(track.clone());
        if self.queue.advance().is_some() {
            self.resume.resume_at = (saved.position_ms > 0).then_some((track, saved.position_ms));
            self.load_current(false, cx);
            cx.notify();
        }
    }

    /// Resumed track: jumps to the saved position as soon as the engine has opened it. Abandoned
    /// if the user has moved on.
    pub(super) fn apply_resume_position(&mut self) {
        let Some((track, ms)) = &self.resume.resume_at else {
            return;
        };
        if !self.queue.current().is_some_and(|c| c.same_track(track)) {
            self.resume.resume_at = None;
            return;
        }
        let Some(status) =
            self.playback.status.as_ref().filter(|_| self.playback.resolving.is_none())
        else {
            return;
        };
        if !matches!(status.state, PlaybackState::Paused | PlaybackState::Playing) {
            return;
        }
        let Some(player) = &self.playback.player else { return };
        // Never past the end: the track would end straight away.
        let end = status.duration.map_or(u64::MAX, |d| d.as_millis() as u64);
        player.seek(Duration::from_millis((*ms).min(end.saturating_sub(2_000))));
        self.resume.resume_at = None;
    }

    /// What to return at the next launch.
    pub(super) fn resume_state(&self) -> crate::resume::Resume {
        let track = self.queue.current().and_then(|t| self.enrich(t));
        let position_ms = match &self.resume.resume_at {
            // Position not yet applied: keep the saved one.
            Some((_, ms)) => *ms,
            None => self
                .playback
                .status
                .as_ref()
                .filter(|_| track.is_some() && self.playback.resolving.is_none())
                .map_or(0, |s| s.position.as_millis() as u64),
        };
        crate::resume::Resume {
            volume: self.playback.volume,
            track: track.map(mixtape_p2p::Track),
            position_ms,
        }
    }

    /// Writes the resume state if it changed: every 5 s at most, or straight away (`now`, on quit).
    pub(in crate::shell) fn save_resume(
        &mut self,
        now: bool,
    ) {
        self.resume.resume_ticks += 1;
        if !now && self.resume.resume_ticks < 25 {
            return;
        }
        self.resume.resume_ticks = 0;
        let state = self.resume_state();
        if self.resume.resume_saved.as_ref() != Some(&state) {
            crate::resume::save(&state);
            self.resume.resume_saved = Some(state);
        }
    }
}
