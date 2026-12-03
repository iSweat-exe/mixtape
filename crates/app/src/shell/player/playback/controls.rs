//! Transport and queue controls: next, previous, seek, volume, shuffle, repeat.

use super::*;

impl AppShell {
    pub(in crate::shell) fn next(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.listen_intercept(mixtape_p2p::Command::Skip, cx) {
            return;
        }
        if self.queue.advance().is_some() {
            self.load_current(self.is_playing() || self.playback.status.is_none(), cx);
        }
    }

    /// As usual players do: back to the start first, then previous track.
    pub(in crate::shell) fn previous(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.listen_intercept(mixtape_p2p::Command::Previous, cx) {
            return;
        }
        let position = self.playback.status.as_ref().map_or(Duration::ZERO, |s| s.position);
        if position > Duration::from_secs(3) {
            self.seek_to(Duration::ZERO, cx);
        } else if self.queue.back().is_some() {
            self.load_current(self.is_playing(), cx);
        }
    }

    pub(in crate::shell) fn seek_ratio(
        &mut self,
        ratio: f32,
        cx: &mut Context<Self>,
    ) {
        if let Some(now) = self.now_playing() {
            let target = Duration::from_millis((f64::from(ratio) * now.duration_ms as f64) as u64);
            self.seek_to(target, cx);
        }
    }

    pub(in crate::shell) fn seek_to(
        &mut self,
        position: Duration,
        cx: &mut Context<Self>,
    ) {
        if self.guest_seek(position, cx) {
            return;
        }
        // Track ended: the engine has no stream left to reposition. Reload it and jump to the
        // requested position, instead of replaying it from the start (or doing nothing).
        let ended = self.playback.resolving.is_none()
            && self.playback.status.as_ref().is_some_and(|s| s.state == PlaybackState::Ended);
        if ended && let Some(track) = self.queue.current().cloned() {
            let ms = position.as_millis() as u64;
            self.resume.resume_at = (ms > 0).then_some((track, ms));
            self.load_current(true, cx);
            return;
        }
        if let Some(player) = &self.playback.player {
            player.seek(position);
            // Immediate display, before the engine confirms.
            if let Some(s) = &mut self.playback.status {
                s.position = position;
            }
            cx.notify();
        }
    }

    pub(in crate::shell) fn set_volume(
        &mut self,
        volume: f32,
        cx: &mut Context<Self>,
    ) {
        self.playback.volume = volume;
        if let Some(player) = &self.playback.player {
            player.set_volume(volume);
        }
        cx.notify();
    }

    pub(in crate::shell) fn toggle_shuffle(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let on = !self.queue.shuffle();
        self.queue.set_shuffle(on, seed);
        cx.notify();
    }

    pub(in crate::shell) fn cycle_repeat(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let next = self.queue.repeat().cycle();
        self.queue.set_repeat(next);
        cx.notify();
    }

    pub(in crate::shell) fn remove_from_queue(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let was_current = self.queue.remove(index);
        if was_current {
            match (self.queue.current().is_some(), &self.playback.player) {
                (true, _) => self.load_current(self.is_playing(), cx),
                (false, Some(p)) => p.stop(),
                (false, None) => {}
            }
        }
        cx.notify();
    }

    pub(in crate::shell) fn move_in_queue(
        &mut self,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        self.queue.move_track(from, to);
        cx.notify();
    }
}
