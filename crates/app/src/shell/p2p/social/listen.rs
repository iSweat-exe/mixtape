//! Synchronized listening: the host publishes its state, the guest follows
//! (track, playback, position) and reports its status.

use super::*;

/// Delay before restarting the host's track on a guest who drifted away from it.
const REFOLLOW_MS: u64 = 3000;

impl AppShell {
    pub(super) fn host_publish(
        &mut self,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.node_service() else {
            return;
        };
        // Votes: the most requested track moves to the top of the upcoming list.
        self.apply_votes(view);
        self.group_radio_tick(view, cx);
        let now = now_ms();
        let np = self.now_playing();
        let state = self.queue.current().and_then(|t| self.enrich(t)).map(|track| {
            let duration = np.as_ref().map(|n| n.duration_ms).unwrap_or(0);
            let mut track = track;
            if duration > 0 {
                track.duration_ms = Some(duration as u32);
            }
            PlaybackState {
                track: Track(track),
                playing: self.is_playing() && self.playback.resolving.is_none(),
                position_ms: np.as_ref().map(|n| n.position_ms).unwrap_or(0),
                at_ms: now,
            }
        });
        let upcoming: Vec<TrackRef> = self
            .queue
            .upcoming()
            .take(5)
            .filter_map(|i| self.queue.tracks().get(i))
            .filter_map(|t| self.enrich(t))
            .collect();
        let keys: Vec<String> = upcoming.iter().map(track_key).collect();
        let changed = match &self.social.published {
            None => true,
            Some((old, old_keys)) => {
                *old_keys != keys
                    || match (old, &state) {
                        (None, None) => false,
                        (Some(a), Some(b)) => {
                            a.track != b.track
                                || a.playing != b.playing
                                || a.position_at(now).abs_diff(b.position_ms) > 1500
                        }
                        _ => true,
                    }
            }
        };
        // Local file on the host: nothing to share, guests learn about it from the message.
        if state.is_none()
            && self.queue.current().is_some_and(|t| !t.provider.is_shareable())
            && self.social.message.is_none()
        {
            self.social.message = Some((false, t!("listen-local-only")));
        }
        // The host also tells which service it is playing through (sent only on change).
        let (provider, status) = match (&state, self.queue.current()) {
            (Some(s), Some(t)) => (
                Some(self.playing_via(t).as_str().to_owned()),
                if s.playing { ListenStatus::Listening } else { ListenStatus::Paused },
            ),
            _ => (None, ListenStatus::Paused),
        };
        service.node().report_listen_status(status, Some(0), provider, false);
        if changed {
            service.node().publish_playback(state.clone(), upcoming);
            self.social.published = Some((state, keys));
            cx.notify();
        }
    }

    /// Host: hands over to a participant; we stay in the session.
    pub(in crate::shell) fn transfer_host(
        &mut self,
        user: PublicKey,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.node_service() else {
            return;
        };
        let node = service.node();
        self.social.message = Some(match node.transfer_host(user) {
            Ok(()) => (true, t!("listen-new-host", name = name)),
            Err(e) => (false, e.to_string()),
        });
        self.social.published = None;
        self.social.listen = node.listening();
        cx.notify();
    }

    /// Host role just moved to this device: the shared queue (upcoming tracks,
    /// votes included) becomes ours, and the state is published right away.
    pub(super) fn become_host(
        &mut self,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) {
        self.queue.clear_upcoming();
        for u in &view.upcoming {
            self.ensure_catalog(&u.track);
            self.queue.add_to_queue(u.track.clone());
        }
        self.social.published = None;
        self.social.following = None;
        self.social.message = Some((true, t!("listen-you-are-host")));
        cx.notify();
    }

    fn apply_votes(
        &mut self,
        view: &ListenView,
    ) {
        let Some(best) = view
            .upcoming
            .iter()
            .enumerate()
            .filter(|(_, u)| u.votes > 0)
            .max_by_key(|(i, u)| (u.votes, std::cmp::Reverse(*i)))
            .map(|(_, u)| track_key(&u.track))
        else {
            return;
        };
        let upcoming: Vec<usize> = self.queue.upcoming().collect();
        let Some(&first) = upcoming.first() else {
            return;
        };
        let from = upcoming
            .iter()
            .copied()
            .find(|&i| self.queue.tracks().get(i).is_some_and(|t| track_key(t) == best));
        if let Some(from) = from
            && from != first
        {
            self.queue.move_track(from, first);
        }
    }

    /// Guest command (rights already checked by the node).
    pub(super) fn apply_listen_command(
        &mut self,
        cmd: Command,
        cx: &mut Context<Self>,
    ) {
        match cmd {
            Command::Pause => {
                if self.is_playing()
                    && let Some(p) = &self.playback.player
                {
                    p.pause();
                }
            }
            Command::Resume => {
                if !self.is_playing() {
                    self.toggle_play(cx);
                }
            }
            Command::Skip => self.next(cx),
            Command::Previous => self.previous(cx),
            Command::Seek(ms) => self.seek_to(Duration::from_millis(ms), cx),
            Command::Play(track) => {
                if track.0.provider.is_shareable() {
                    self.ensure_catalog(&track.0);
                    self.play_collection(std::slice::from_ref(&track.0.id), 0, None, cx);
                }
            }
            Command::Add(track) => {
                if track.0.provider.is_shareable() {
                    self.ensure_catalog(&track.0);
                    // Empty queue: the proposed track starts right away.
                    self.queue_tracks(vec![track.0], false, cx);
                }
            }
            Command::Vote(_) => {}
        }
        cx.notify();
    }

    pub(super) fn guest_follow(
        &mut self,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.node_service() else {
            return;
        };
        let node = service.node();
        let Some(state) = view.now.clone() else {
            node.report_listen_status(ListenStatus::Paused, None, None, false);
            return;
        };
        let host = &state.track.0;
        let key = track_key(host);
        let same = self.queue.current().is_some_and(|t| t.same_track(host));
        if !same {
            // New host track, or the guest drifted off it (track started locally,
            // request refused...): go back to it, without looping on restarts.
            let now = now_ms();
            if self.social.following.as_deref() != Some(&key)
                || now.saturating_sub(self.social.followed_at) > REFOLLOW_MS
            {
                tracing::debug!(track = %key, "shared listening: guest follows the host's track");
                self.ensure_catalog(host);
                self.social.applying_host = true;
                self.play_collection(std::slice::from_ref(&host.id), 0, None, cx);
                self.social.applying_host = false;
                self.social.following = Some(key);
                self.social.followed_at = now;
                self.social.last_seek_ms = 0;
                self.social.seeks.clear();
            }
            node.report_listen_status(ListenStatus::Buffering, None, None, false);
            return;
        }
        let np = self.now_playing();
        let provider = self.queue.current().map(|t| self.playing_via(t));
        let substitute = provider.is_some_and(|p| p != host.provider);
        let provider_s = provider.map(|p| p.as_str().to_owned());
        let loading = self.playback.resolving.is_some()
            || matches!(
                self.playback.status.as_ref().map(|s| &s.state),
                Some(mixtape_audio::PlaybackState::Loading) | None
            );
        if loading {
            node.report_listen_status(ListenStatus::Buffering, None, provider_s, substitute);
            return;
        }
        if let Some(player) = self.playback.player.clone() {
            let playing = matches!(
                self.playback.status.as_ref().map(|s| &s.state),
                Some(mixtape_audio::PlaybackState::Playing)
            );
            if state.playing && !playing {
                player.play();
            } else if !state.playing && playing {
                player.pause();
            }
        }
        let Some(expected) = view.expected_position_ms() else {
            // Clock not synced yet (no ping succeeded): we cannot re-align, but the
            // track is loaded. Without this report, the host would keep showing
            // the "buffering" status.
            let status = if state.playing { ListenStatus::Listening } else { ListenStatus::Paused };
            node.report_listen_status(status, None, provider_s, substitute);
            return;
        };
        let local = np.as_ref().map(|n| n.position_ms).unwrap_or(0);
        let force = std::mem::take(&mut self.social.resync);
        let step = catch_up(
            expected,
            local,
            state.playing,
            force,
            now_ms(),
            &mut self.social.last_seek_ms,
            &mut self.social.seeks,
        );
        if let Some(target) = step.seek_to {
            self.social.applying_host = true;
            self.seek_to(Duration::from_millis(target), cx);
            self.social.applying_host = false;
        }
        node.report_listen_status(step.status, Some(step.drift), provider_s, substitute);
    }

    /// Guest acting on its own (not following the host): its actions are requests to the host.
    fn guest_acting(&self) -> bool {
        !self.social.applying_host && self.social.listen.as_ref().is_some_and(|v| !v.am_host)
    }

    /// Guest: a track picked here (clicked title, queue, previous...) is requested
    /// from the host instead of playing alone. If the host refuses, the guest
    /// returns to the host's track on the next tick.
    pub(in crate::shell) fn guest_wants_track(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.guest_acting() {
            return false;
        }
        let Some(view) = self.social.listen.clone() else {
            return false;
        };
        let Some(current) = self.queue.current().cloned() else {
            return false;
        };
        if view.now.as_ref().is_some_and(|s| s.track.0.same_track(&current)) {
            return false;
        }
        match self.enrich(&current) {
            // Without the right to control playback, the track is proposed (added to the queue).
            Some(track) if view.my_rights.skip => {
                self.listen_intercept(Command::Play(Track(track)), cx);
            }
            Some(track) => {
                if self.listen_intercept(Command::Add(Track(track)), cx) && view.my_rights.add {
                    self.social.message = Some((true, t!("listen-proposed")));
                }
            }
            None => {
                self.social.message = Some((false, t!("listen-local-only")));
                cx.notify();
            }
        }
        // Immediately return to the host's track while waiting for its answer.
        self.social.followed_at = 0;
        true
    }

    /// Guest: a seek within the track is requested from the host.
    pub(in crate::shell) fn guest_seek(
        &mut self,
        position: Duration,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.guest_acting() {
            return false;
        }
        self.listen_intercept(Command::Seek(position.as_millis() as u64), cx);
        // Re-align on the host, whether it accepted or not.
        self.social.resync = true;
        true
    }

    /// Adds to the queue (`next`: right after the current track). In a session
    /// as a guest, each track is proposed to the host, who owns the shared queue.
    pub(in crate::shell) fn queue_tracks(
        &mut self,
        tracks: Vec<TrackRef>,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        if self.guest_acting() {
            let shareable: Vec<TrackRef> = tracks.iter().filter_map(|t| self.enrich(t)).collect();
            if shareable.is_empty() {
                self.social.message = Some((false, t!("listen-local-only")));
            }
            for t in shareable {
                self.listen_intercept(Command::Add(Track(t)), cx);
            }
            cx.notify();
            return;
        }
        let start = self.queue.current().is_none();
        if next {
            for t in tracks.into_iter().rev() {
                self.queue.insert_next(t);
            }
        } else {
            for t in tracks {
                self.queue.add_to_queue(t);
            }
        }
        if start && self.queue.advance().is_some() {
            self.load_current(true, cx);
        }
        cx.notify();
    }

    /// Guest in a session without the right to run `cmd`: the matching control
    /// is greyed out instead of answering with an error.
    pub(in crate::shell) fn guest_denied(
        &self,
        cmd: &Command,
    ) -> bool {
        self.social
            .listen
            .as_ref()
            .is_some_and(|v| !v.am_host && !v.my_rights.allows(cmd))
    }

    /// Can the user choose what plays? No for a guest in a session without the
    /// right to control playback: they can only propose tracks ("+").
    pub(in crate::shell) fn can_pick_tracks(&self) -> bool {
        // A guest following the host applies the host's choice, so it is not the
        // guest who picks. Without this exception, a "host controls" session never
        // started the host's track on the guest, which stayed waiting.
        self.social.applying_host || !self.guest_denied(&Command::Skip)
    }

    /// On a guest, the player buttons become requests to the host.
    /// Returns `true` if the action was handled (sent or refused).
    pub(in crate::shell) fn listen_intercept(
        &mut self,
        cmd: Command,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(view) = self.social.listen.clone().filter(|v| !v.am_host) else {
            return false;
        };
        let Some(service) = self.node_service() else {
            return false;
        };
        if !view.my_rights.allows(&cmd) {
            // Forbidden commands are greyed out: a keyboard shortcut that still
            // gets through is ignored, without an error message.
            return true;
        }
        if let Err(e) = service.node().listen_command(cmd) {
            self.social.message = Some((false, e.to_string()));
        }
        cx.notify();
        true
    }
}

/// What the guest must do to stay in sync with the host.
#[derive(Debug, PartialEq, Eq)]
struct CatchUp {
    /// Local lead (+) or lag (−) against the expected position, in ms.
    drift: i64,
    seek_to: Option<u64>,
    status: ListenStatus,
}

/// Seeks when the gap exceeds the threshold (or on request), never more than once
/// per grace period; "drifted" if the gap stays large despite several recent
/// seeks. Updates the last seek time and history.
#[allow(clippy::too_many_arguments, reason = "internal helper function")]
fn catch_up(
    expected: u64,
    local: u64,
    playing: bool,
    force: bool,
    now: u64,
    last_seek_ms: &mut u64,
    seeks: &mut Vec<u64>,
) -> CatchUp {
    let drift = local as i64 - expected as i64;
    let mut seek_to = None;
    if (force || drift.abs() > DRIFT_SEEK_MS)
        && now.saturating_sub(*last_seek_ms) > SEEK_COOLDOWN_MS
    {
        // Seek slightly ahead: the engine needs time to resume after the jump.
        seek_to = Some(if playing { expected + 120 } else { expected });
        *last_seek_ms = now;
        seeks.push(now);
    }
    seeks.retain(|t| now.saturating_sub(*t) < 20_000);
    let status = if !playing {
        ListenStatus::Paused
    } else if drift.abs() > DRIFT_BAD_MS && seeks.len() >= 3 {
        ListenStatus::Drifted
    } else {
        ListenStatus::Listening
    };
    CatchUp { drift, seek_to, status }
}

#[cfg(test)]
mod tests {
    use super::{CatchUp, SEEK_COOLDOWN_MS, catch_up};
    use mixtape_p2p::ListenStatus;

    #[test]
    fn small_drift_is_left_alone() {
        let (mut last, mut seeks) = (0, Vec::new());
        let r = catch_up(10_000, 10_200, true, false, 100_000, &mut last, &mut seeks);
        assert_eq!(r, CatchUp { drift: 200, seek_to: None, status: ListenStatus::Listening });
    }

    #[test]
    fn large_drift_seeks_once_per_cooldown() {
        let (mut last, mut seeks) = (0, Vec::new());
        let r = catch_up(10_000, 12_000, true, false, 100_000, &mut last, &mut seeks);
        assert_eq!(r.seek_to, Some(10_120));
        // Right after: wait for the grace period to end.
        let r = catch_up(10_000, 12_000, true, false, 101_000, &mut last, &mut seeks);
        assert_eq!(r.seek_to, None);
        // Paused: exact seek, status "paused".
        let r = catch_up(
            10_000,
            12_000,
            false,
            false,
            100_001 + SEEK_COOLDOWN_MS,
            &mut last,
            &mut seeks,
        );
        assert_eq!((r.seek_to, r.status), (Some(10_000), ListenStatus::Paused));
    }

    #[test]
    fn repeated_seeks_without_effect_mean_drifted() {
        let (mut last, mut seeks) = (0, Vec::new());
        let mut now = 100_000;
        let mut status = ListenStatus::Listening;
        for _ in 0..3 {
            status = catch_up(10_000, 15_000, true, false, now, &mut last, &mut seeks).status;
            now += SEEK_COOLDOWN_MS + 1;
        }
        assert_eq!(status, ListenStatus::Drifted);
        // An explicit request seeks even with a small gap.
        let r = catch_up(10_000, 10_100, true, true, now, &mut last, &mut seeks);
        assert!(r.seek_to.is_some());
    }
}
