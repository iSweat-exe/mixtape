//! Écoute synchronisée : l'hôte publie son état, l'invité suit (piste, lecture,
//! position) et rapporte son statut.

use super::*;

/// Délai avant de relancer la piste de l'hôte chez un invité qui s'en est écarté.
const REFOLLOW_MS: u64 = 3000;

impl AppShell {
    // ── Écoute synchronisée : hôte ────────────────────────────────────────

    pub(super) fn host_publish(&mut self, view: &ListenView, cx: &mut Context<Self>) {
        let Some(service) = self.node_service() else {
            return;
        };
        // Votes : le titre le plus demandé passe en tête des prochains.
        self.apply_votes(view);
        let now = now_ms();
        let np = self.now_playing();
        let state = self
            .queue
            .current()
            .and_then(|t| self.enrich(t))
            .map(|track| {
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
        // Fichier local chez l'hôte : rien à partager, les invités l'apprennent.
        if state.is_none()
            && self
                .queue
                .current()
                .is_some_and(|t| !t.provider.is_shareable())
            && self.social.message.is_none()
        {
            self.social.message = Some((false, t!("listen-local-only")));
        }
        if changed {
            service.node().publish_playback(state.clone(), upcoming);
            self.social.published = Some((state, keys));
            cx.notify();
        }
    }

    /// Hôte : passe la main à un participant ; on reste dans la session.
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

    /// La main vient de passer à cet appareil : la file commune (titres à
    /// venir, votes compris) devient la nôtre, et l'état est publié aussitôt.
    pub(super) fn become_host(&mut self, view: &ListenView, cx: &mut Context<Self>) {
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
        let Some(&first) = upcoming.first() else {
            return;
        };
        let from = upcoming.iter().copied().find(|&i| {
            self.queue
                .tracks()
                .get(i)
                .is_some_and(|t| track_key(t) == best)
        });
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
                    // File vide : le titre proposé démarre aussitôt.
                    self.queue_tracks(vec![track.0], false, cx);
                }
            }
            Command::Vote(_) => {}
        }
        cx.notify();
    }

    // ── Écoute synchronisée : invité ──────────────────────────────────────

    pub(super) fn guest_follow(&mut self, view: &ListenView, cx: &mut Context<Self>) {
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
            // Nouvelle piste de l'hôte, ou l'invité s'en est écarté (titre lancé
            // ici, demande refusée…) : on y revient, sans relancer en boucle.
            let now = now_ms();
            if self.social.following.as_deref() != Some(&key)
                || now.saturating_sub(self.social.followed_at) > REFOLLOW_MS
            {
                tracing::debug!(track = %key, "écoute partagée : l'invité suit la piste de l'hôte");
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
        let Some(expected) = view.expected_position_ms() else {
            // Horloge pas encore calée (aucun ping abouti) : on ne peut pas se
            // recaler, mais le titre est chargé. Sans ce rapport, le statut
            // « mise en mémoire tampon » resterait affiché chez l'hôte.
            let status = if state.playing {
                ListenStatus::Listening
            } else {
                ListenStatus::Paused
            };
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

    /// Invité qui agit lui-même (pas en suivant l'hôte) : ses actions sont des
    /// demandes à l'hôte.
    fn guest_acting(&self) -> bool {
        !self.social.applying_host && self.social.listen.as_ref().is_some_and(|v| !v.am_host)
    }

    /// Invité : la piste choisie ici (clic sur un titre, file, précédent…) est
    /// demandée à l'hôte au lieu d'être lue seule. Si l'hôte refuse, l'invité
    /// revient sur sa piste au battement suivant.
    pub(in crate::shell) fn guest_wants_track(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.guest_acting() {
            return false;
        }
        let Some(view) = self.social.listen.clone() else {
            return false;
        };
        let Some(current) = self.queue.current().cloned() else {
            return false;
        };
        if view
            .now
            .as_ref()
            .is_some_and(|s| s.track.0.same_track(&current))
        {
            return false;
        }
        match self.enrich(&current) {
            // Sans le droit de piloter, le titre est proposé (ajouté à la suite).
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
        // Retour immédiat sur la piste de l'hôte en attendant sa réponse.
        self.social.followed_at = 0;
        true
    }

    /// Invité : un saut dans la piste est demandé à l'hôte.
    pub(in crate::shell) fn guest_seek(
        &mut self,
        position: Duration,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.guest_acting() {
            return false;
        }
        self.listen_intercept(Command::Seek(position.as_millis() as u64), cx);
        // Recalage sur l'hôte, qu'il ait accepté ou non.
        self.social.resync = true;
        true
    }

    /// Ajoute à la file (`next` : juste après la piste en cours). Invité d'une
    /// session : chaque titre est proposé à l'hôte, qui tient la file commune.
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

    /// Invité d'une session sans le droit de faire `cmd` : le contrôle
    /// correspondant est grisé au lieu de répondre par une erreur.
    pub(in crate::shell) fn guest_denied(&self, cmd: &Command) -> bool {
        self.social
            .listen
            .as_ref()
            .is_some_and(|v| !v.am_host && !v.my_rights.allows(cmd))
    }

    /// Peut-on choisir ce qui joue ? Non pour un invité d'une session sans le
    /// droit de piloter : il peut seulement proposer des titres (« + »).
    pub(in crate::shell) fn can_pick_tracks(&self) -> bool {
        // Un invité qui suit l'hôte applique le choix de l'hôte : ce n'est pas
        // lui qui choisit. Sans cette exception, une session « l'hôte pilote »
        // ne lançait jamais la piste de l'hôte chez l'invité, resté en attente.
        self.social.applying_host || !self.guest_denied(&Command::Skip)
    }

    /// Chez un invité, les boutons du lecteur deviennent des demandes à l'hôte.
    /// Renvoie `true` si l'action est prise en charge (envoyée ou refusée).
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
            // Les commandes interdites sont grisées : un raccourci clavier
            // qui passe quand même est ignoré, sans message d'erreur.
            return true;
        }
        if let Err(e) = service.node().listen_command(cmd) {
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
    if (force || drift.abs() > DRIFT_SEEK_MS)
        && now.saturating_sub(*last_seek_ms) > SEEK_COOLDOWN_MS
    {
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
    CatchUp {
        drift,
        seek_to,
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::{CatchUp, SEEK_COOLDOWN_MS, catch_up};
    use mixtape_sync::ListenStatus;

    #[test]
    fn small_drift_is_left_alone() {
        let (mut last, mut seeks) = (0, Vec::new());
        let r = catch_up(10_000, 10_200, true, false, 100_000, &mut last, &mut seeks);
        assert_eq!(
            r,
            CatchUp {
                drift: 200,
                seek_to: None,
                status: ListenStatus::Listening
            }
        );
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
        // Une demande explicite saute même avec un petit écart.
        let r = catch_up(10_000, 10_100, true, true, now, &mut last, &mut seeks);
        assert!(r.seek_to.is_some());
    }
}
