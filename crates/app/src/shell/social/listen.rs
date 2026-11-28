//! Écoute synchronisée : l'hôte publie son état, l'invité suit (piste, lecture,
//! position) et rapporte son statut.

use super::*;

impl AppShell {
    // ── Écoute synchronisée : hôte ────────────────────────────────────────

    pub(super) fn host_publish(&mut self, view: &ListenView, cx: &mut Context<Self>) {
        let Some(service) = self.node_service() else { return };
        // Votes : le titre le plus demandé passe en tête des prochains.
        self.apply_votes(view);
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
                playing: self.is_playing() && self.resolving.is_none(),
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
        if changed {
            service.node().publish_playback(state.clone(), upcoming);
            self.social.published = Some((state, keys));
            cx.notify();
        }
    }

    fn apply_votes(&mut self, view: &ListenView) {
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
        let Some(&first) = upcoming.first() else { return };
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

    /// Commande d'un invité (droits déjà vérifiés par le nœud).
    pub(super) fn apply_listen_command(&mut self, cmd: Command, cx: &mut Context<Self>) {
        match cmd {
            Command::Pause => {
                if self.is_playing()
                    && let Some(p) = &self.player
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
            Command::Add(track) => {
                if track.0.provider.is_shareable() {
                    self.ensure_catalog(&track.0);
                    self.queue.add_to_queue(track.0);
                }
            }
            Command::Vote(_) => {}
        }
        cx.notify();
    }

    // ── Écoute synchronisée : invité ──────────────────────────────────────

    pub(super) fn guest_follow(&mut self, view: &ListenView, cx: &mut Context<Self>) {
        let Some(service) = self.node_service() else { return };
        let node = service.node();
        let Some(state) = view.now.clone() else {
            node.report_listen_status(ListenStatus::Paused, None, None, false);
            return;
        };
        let host = &state.track.0;
        let key = track_key(host);
        let same = self.queue.current().is_some_and(|t| t.same_track(host));
        if !same {
            if self.social.following.as_deref() != Some(&key) {
                self.ensure_catalog(host);
                self.play_collection(std::slice::from_ref(&host.id), 0, None, cx);
                self.social.following = Some(key);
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
        let loading = self.resolving.is_some()
            || matches!(
                self.status.as_ref().map(|s| &s.state),
                Some(mixtape_audio::PlaybackState::Loading) | None
            );
        if loading {
            node.report_listen_status(ListenStatus::Buffering, None, provider_s, substitute);
            return;
        }
        // Lecture ou pause comme l'hôte.
        if let Some(player) = self.player.clone() {
            let playing = matches!(
                self.status.as_ref().map(|s| &s.state),
                Some(mixtape_audio::PlaybackState::Playing)
            );
            if state.playing && !playing {
                player.play();
            } else if !state.playing && playing {
                player.pause();
            }
        }
        let Some(expected) = view.expected_position_ms() else { return };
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
            self.seek_to(Duration::from_millis(target), cx);
        }
        node.report_listen_status(step.status, Some(step.drift), provider_s, substitute);
    }

    /// Chez un invité, les boutons du lecteur deviennent des demandes à l'hôte.
    /// Renvoie `true` si l'action est prise en charge (envoyée ou refusée).
    pub(in crate::shell) fn listen_intercept(&mut self, cmd: Command, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.social.listen.clone().filter(|v| !v.am_host) else {
            return false;
        };
        let Some(service) = self.node_service() else { return false };
        if !view.my_rights.allows(&cmd) {
            self.social.message = Some((false, t!("listen-no-right")));
        } else if let Err(e) = service.node().listen_command(cmd) {
            self.social.message = Some((false, e.to_string()));
        }
        cx.notify();
        true
    }
}

/// Ce que l'invité doit faire pour rester calé sur l'hôte.
#[derive(Debug, PartialEq, Eq)]
struct CatchUp {
    /// Avance (+) ou retard (−) local sur la position attendue, en ms.
    drift: i64,
    /// Position où sauter, s'il faut sauter.
    seek_to: Option<u64>,
    status: ListenStatus,
}

/// Saute quand l'écart dépasse le seuil (ou sur demande), jamais plus d'une
/// fois par délai de grâce ; « décalé » si l'écart reste grand malgré
/// plusieurs sauts récents. Met à jour l'heure du dernier saut et l'historique.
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
    if (force || drift.abs() > DRIFT_SEEK_MS) && now.saturating_sub(*last_seek_ms) > SEEK_COOLDOWN_MS {
        // Un peu d'avance : le temps que le moteur reprenne après le saut.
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
    use super::{catch_up, CatchUp, SEEK_COOLDOWN_MS};
    use mixtape_sync::ListenStatus;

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
        // Juste après : on attend la fin du délai de grâce.
        let r = catch_up(10_000, 12_000, true, false, 101_000, &mut last, &mut seeks);
        assert_eq!(r.seek_to, None);
        // En pause : saut exact, statut « en pause ».
        let r = catch_up(10_000, 12_000, false, false, 100_001 + SEEK_COOLDOWN_MS, &mut last, &mut seeks);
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
        // Une demande explicite saute même avec un petit écart.
        let r = catch_up(10_000, 10_100, true, true, now, &mut last, &mut seeks);
        assert!(r.seek_to.is_some());
    }
}
