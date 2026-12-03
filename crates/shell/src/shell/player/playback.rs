//! Lecture : lien entre la file (`mixtape-core`), le moteur (`mixtape-audio`) et
//! l'interface. Toutes les actions de lecture passent par ici.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_audio::{PlaybackState, Player, PlayerEvent, SourceSpec, Status};
use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::AudioSource;
use mixtape_ui::components::{Banner, Button, Tone};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;

use crate::library::{self, LocalTrack};
use crate::shell::AppShell;

/// Piste affichée par la barre de lecture.
#[derive(Debug, Clone)]
pub(in crate::shell) struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub provider: ProviderId,
    pub monogram: String,
    pub color: mixtape_theme::Color,
    pub image: Option<PathBuf>,
    pub album: Option<String>,
    /// Service d'origine quand la piste est rejouée ailleurs par repli.
    pub fallback_from: Option<ProviderId>,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub playing: bool,
}

/// Ce qu'il faut pour afficher une piste de la file, locale ou d'un service.
#[derive(Debug, Clone)]
pub(in crate::shell) struct TrackDisplay {
    pub title: String,
    pub artist: String,
    pub provider: ProviderId,
    pub monogram: String,
    pub color: mixtape_theme::Color,
    pub image: Option<PathBuf>,
    pub album: Option<String>,
    pub duration_ms: u64,
}

/// Source décodable par le moteur, à partir de ce que renvoie un provider.
pub(in crate::shell) fn to_spec(source: AudioSource) -> Result<SourceSpec, String> {
    match source {
        AudioSource::Http { url, headers } => Ok(SourceSpec::Http { url, headers }),
        AudioSource::Hls { url, headers, container } => {
            Ok(SourceSpec::Hls { url, headers, container })
        }
        AudioSource::Media { reader, len, container } => Ok(SourceSpec::Media {
            // Deux traits `ReadSeek` (provider, moteur) : la boîte implémente les deux.
            media: mixtape_audio::MediaHandle::new(Box::new(reader), len),
            container,
        }),
        AudioSource::Reader(_) => Err("source non prise en charge".into()),
    }
}

/// Indice au hasard dans `0..len` (0 si vide), tiré de l'horloge.
pub(in crate::shell) fn random_index(len: usize) -> usize {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as usize);
    nanos.checked_rem(len).unwrap_or(0)
}

impl AppShell {
    pub(in crate::shell) fn local_track(
        &self,
        track: &TrackRef,
    ) -> Option<&LocalTrack> {
        (track.provider == ProviderId::Local)
            .then(|| track.id.parse::<usize>().ok())
            .flatten()
            .and_then(|i| self.library.get(i))
    }

    pub(in crate::shell) fn display(
        &self,
        track: &TrackRef,
    ) -> Option<TrackDisplay> {
        if let Some(local) = self.local_track(track) {
            return Some(TrackDisplay {
                title: local.title.clone(),
                artist: local.artist.clone(),
                provider: ProviderId::Local,
                monogram: local.monogram.clone(),
                color: local.color,
                image: None,
                album: local.album.clone(),
                duration_ms: local.duration_ms,
            });
        }
        let remote = self.catalog.get(&track.id).filter(|r| r.provider == track.provider)?;
        Some(TrackDisplay {
            title: remote.title.clone(),
            artist: remote.artist.clone(),
            provider: remote.provider,
            monogram: remote.monogram.clone(),
            color: remote.color,
            image: self.artwork_for(remote),
            album: remote.album.clone(),
            duration_ms: remote.duration_ms,
        })
    }

    /// La piste en cours est-elle aimée ?
    pub(in crate::shell) fn is_liked(&self) -> bool {
        self.queue.current().is_some_and(|t| self.likes.contains(t))
    }

    /// Cœur du lecteur : aime la piste en cours (avec ses métadonnées et sa
    /// pochette), ou n'aime plus.
    pub(in crate::shell) fn toggle_like(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.queue.current().cloned() else {
            return;
        };
        let Some(track) = self.enrich(&current) else {
            self.playback_error = Some(t!("like-local-unsupported"));
            cx.notify();
            return;
        };
        self.ensure_catalog(&track);
        if let Err(e) = self.likes.toggle(track) {
            self.settings_error = Some(e);
        }
        cx.notify();
    }

    /// Identifiants des titres aimés : ceux d'ici d'abord, puis YouTube Music
    /// et Spotify, sans doublon.
    pub(in crate::shell) fn liked_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.likes.tracks().iter().map(|t| t.id.clone()).collect();
        if let Some(crate::shell::ytmusic::View::Ready(lib)) = &self.browse.library {
            ids.extend(lib.liked.iter().map(|s| s.video_id.clone()));
        }
        if let Some(crate::shell::ytmusic::View::Ready(lib)) = &self.spotify_state.library {
            ids.extend(lib.liked.iter().cloned());
        }
        let mut seen = std::collections::HashSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        ids
    }

    pub(in crate::shell) fn is_playing(&self) -> bool {
        self.resolving.is_some()
            || matches!(
                self.status.as_ref().map(|s| &s.state),
                Some(PlaybackState::Playing | PlaybackState::Loading)
            )
    }

    pub(in crate::shell) fn now_playing(&self) -> Option<NowPlaying> {
        let track = self.display(self.queue.current()?)?;
        // Flux en cours de résolution : pas encore d'état moteur pour cette piste.
        let status = self.status.as_ref().filter(|_| self.resolving.is_none());
        let duration_ms = status
            .and_then(|s| s.duration)
            .map(|d| d.as_millis() as u64)
            .filter(|&d| d > 0)
            .unwrap_or(track.duration_ms);
        // Piste rejouée par repli : on montre le service qui la joue vraiment.
        let provider = match self.playing_via(self.queue.current()?) {
            ProviderId::YtMusic => ProviderId::YtMusic,
            _ => track.provider,
        };
        let fallback_from = (provider != track.provider).then_some(track.provider);
        Some(NowPlaying {
            title: track.title.clone(),
            artist: track.artist.clone(),
            provider,
            monogram: track.monogram.clone(),
            color: track.color,
            image: track.image.clone(),
            album: track.album.clone(),
            fallback_from,
            duration_ms,
            position_ms: status.map_or(0, |s| s.position.as_millis() as u64),
            playing: self.is_playing(),
        })
    }

    /// La sortie audio est ouverte (ou n'a pas pu l'être).
    pub(in crate::shell) fn audio_opened(
        &mut self,
        result: Result<Player, mixtape_audio::Error>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(player) => {
                player.set_volume(self.volume);
                self.player = Some(player);
            }
            Err(e) => {
                tracing::error!("sortie audio : {e}");
                self.audio_error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    /// Relit les sorties audio du système (à l'ouverture du dialogue).
    pub(in crate::shell) fn refresh_outputs(&mut self) {
        self.outputs = mixtape_audio::output_devices();
    }

    /// Rang de la sortie en service dans `outputs` : celle choisie, sinon celle par défaut.
    pub(in crate::shell) fn selected_output(&self) -> Option<usize> {
        let wanted = self.settings.audio.output.as_deref();
        self.outputs
            .iter()
            .position(|d| Some(d.name.as_str()) == wanted)
            .or_else(|| self.outputs.iter().position(|d| d.is_default))
    }

    /// Bascule la lecture sur la sortie `index` de `outputs` : le moteur est rouvert sur ce
    /// périphérique (en arrière-plan, comme au lancement), puis la piste en cours reprend
    /// à la même position, en lecture ou en pause comme avant.
    pub(in crate::shell) fn pick_output(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(device) = self.outputs.get(index).cloned() else {
            return;
        };
        if self.selected_output() == Some(index) {
            return;
        }
        self.settings.audio.output = (!device.is_default).then(|| device.name.clone());
        self.persist_settings();
        let was_playing = self.is_playing();
        let position_ms = self.status.as_ref().map_or(0, |s| s.position.as_millis() as u64);
        let name = device.name;
        let open = cx.background_executor().spawn(async move { Player::open(Some(&name)) });
        cx.spawn(async move |this, cx| {
            let result = open.await;
            let _ = this.update(cx, |shell, cx| {
                shell.output_switched(result, was_playing, position_ms, cx)
            });
        })
        .detach();
        cx.notify();
    }

    fn output_switched(
        &mut self,
        result: Result<Player, mixtape_audio::Error>,
        was_playing: bool,
        position_ms: u64,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(player) => {
                player.set_volume(self.volume);
                if let Some(old) = self.player.replace(player) {
                    old.stop();
                }
                self.audio_error = None;
                if let Some(track) = self.queue.current().cloned() {
                    self.resume_at = (position_ms > 0).then_some((track, position_ms));
                    self.load_current(was_playing, cx);
                }
            }
            Err(e) => {
                tracing::error!("sortie audio : {e}");
                self.audio_error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    /// Lit l'état du moteur et traite la fin de piste.
    #[allow(clippy::cognitive_complexity, reason = "machine à états de la lecture")]
    pub(in crate::shell) fn tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        // Fichier sorti de la fenêtre sans être déposé : le voile disparaît.
        if self
            .drag
            .file_over
            .is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(500))
        {
            self.drag.file_over = None;
            cx.notify();
        }
        self.sync_visuals(cx);
        self.sync_presence();
        self.sharing_tick(cx);
        self.ytdlp_tick(cx);
        // Titres aimés : fiches au catalogue pour les lire et les afficher.
        if !self.likes_cataloged {
            self.likes_cataloged = true;
            for t in self.likes.tracks().to_vec() {
                self.ensure_catalog(&t);
            }
        }
        // Bandeaux de résultat : ils s'effacent seuls au bout de quelques secondes.
        let [social_fade, sharing_fade] = &mut self.banner_fade;
        if social_fade.expire(&mut self.social.message)
            | sharing_fade.expire(&mut self.sharing.message)
        {
            cx.notify();
        }
        // Dernière piste du lancement précédent, en pause à sa position.
        // Attend que la sortie audio soit ouverte (ou en échec) pour charger la piste.
        if (self.player.is_some() || self.audio_error.is_some())
            && let Some(saved) = self.restore.take()
        {
            self.restore_session(saved, cx);
        }
        self.apply_resume_position();
        self.save_resume(false);
        // Pochettes vues à l'écran mais pas encore en cache.
        for url in self.artwork.take_wanted() {
            self.ensure_artwork(&url, cx);
        }
        for (provider, id) in self.artwork.take_meta_wanted() {
            self.resolve_artwork(provider, id, cx);
        }
        for query in self.artwork.take_artist_wanted() {
            self.resolve_artist_photo(query, cx);
        }
        let Some(player) = self.player.clone() else {
            return;
        };
        for event in player.poll_events() {
            match event {
                PlayerEvent::Ended { load_id } if load_id == self.current_load => {
                    if self.queue.advance_auto().is_some() {
                        self.load_current(true, cx);
                    }
                }
                PlayerEvent::Failed { load_id, message } if load_id == self.current_load => {
                    tracing::warn!(load_id, "lecture impossible : {message}");
                    self.playback_error = Some(message);
                }
                PlayerEvent::OutputError(message) => {
                    tracing::error!("sortie audio : {message}");
                    self.audio_error = Some(message);
                    cx.notify();
                }
                _ => {}
            }
        }
        self.observe_status(player.status(), cx);
    }

    /// Mémorise la lecture du moteur et redessine si quelque chose de visible change.
    fn observe_status(
        &mut self,
        status: Status,
        cx: &mut Context<Self>,
    ) {
        if self.status.as_ref() != Some(&status) {
            // Toujours mémorisé (la position sert à l'extrapolation et à la reprise),
            // mais l'interface n'est redessinée que si quelque chose de visible change :
            // sinon chaque tick (5 par seconde) reconstruirait toute la page pour rien.
            // Lecteur plein écran ouvert : les paroles suivent chaque lecture du moteur.
            let step = if self.full_player.is_some() { Duration::ZERO } else { POSITION_STEP };
            let redraw = needs_redraw(self.status.as_ref(), &status, self.drawn_position, step);
            if redraw {
                self.drawn_position = status.position;
            }
            let now = std::time::Instant::now();
            self.clock.observe(
                status.position.as_millis() as u64,
                matches!(status.state, PlaybackState::Playing),
                now,
            );
            self.status = Some(status);
            self.status_at = now;
            if redraw {
                cx.notify();
            }
        }
    }

    /// Envoie la piste en cours de la file au moteur.
    pub(in crate::shell) fn load_current(
        &mut self,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if self.guest_wants_track(cx) {
            return;
        }
        let (Some(player), Some(track)) = (self.player.clone(), self.queue.current().cloned())
        else {
            return;
        };
        self.playback_error = None;
        self.resolve_generation += 1;
        let generation = self.resolve_generation;

        if let Some(path) = self.local_track(&track).map(|l| l.path.clone()) {
            self.resolving = None;
            self.current_load = player.load(SourceSpec::File(path), !autoplay);
            cx.notify();
            return;
        }
        self.pending_match = None;
        match track.provider {
            ProviderId::SoundCloud if self.provider_usable(ProviderId::SoundCloud) => {
                let soundcloud = self.soundcloud.clone();
                let id = track.id.parse::<u64>().unwrap_or_default();
                // Titre protégé (flux chiffrés) ou sans flux lisible : on tente
                // son équivalent sur YouTube Music plutôt que d'échouer.
                self.resolve_and_load_with_fallback(
                    generation,
                    autoplay,
                    cx,
                    Some(track.clone()),
                    move || soundcloud.stream(id).map_err(|e| e.to_string()),
                );
            }
            ProviderId::YtMusic => self.load_ytmusic(track.id, generation, autoplay, cx),
            ProviderId::Spotify => self.load_spotify(track, generation, autoplay, cx),
            // Service non connecté (ou lecture pas encore prise en charge) : repli.
            _ => self.load_via_fallback(track, generation, autoplay, cx),
        }
    }

    /// Demande l'adresse du flux au service en arrière-plan, puis l'envoie au moteur.
    pub(in crate::shell) fn resolve_and_load(
        &mut self,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
        resolve: impl FnOnce() -> Result<AudioSource, String> + Send + 'static,
    ) {
        self.resolve_and_load_with_fallback(generation, autoplay, cx, None, resolve);
    }

    /// Comme `resolve_and_load`, mais si le service échoue et que `fallback`
    /// est fourni, cherche l'équivalent de cette piste sur YouTube Music.
    pub(in crate::shell) fn resolve_and_load_with_fallback(
        &mut self,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
        fallback: Option<TrackRef>,
        resolve: impl FnOnce() -> Result<AudioSource, String> + Send + 'static,
    ) {
        let Some(player) = self.player.clone() else {
            return;
        };
        player.stop();
        self.resolving = Some(generation);
        cx.notify();
        let task = cx.background_executor().spawn(async move { resolve().and_then(to_spec) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                // Une autre piste a été demandée entre-temps.
                if shell.resolve_generation != generation {
                    return;
                }
                shell.resolving = None;
                match result {
                    Ok(spec) => shell.current_load = player.load(spec, !autoplay),
                    Err(e) if fallback.is_some() => {
                        tracing::warn!("flux introuvable : {e} ; recherche d'un équivalent");
                        if let Some(track) = fallback {
                            shell.load_via_fallback(track, generation, autoplay, cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("flux introuvable : {e}");
                        // `yt-dlp` manquant : boîte de dialogue au lieu d'une erreur.
                        shell.playback_error = shell.playback_failure(e, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn play_queue_index(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if !self.can_pick_tracks() {
            return;
        }
        if self.queue.jump_to(index).is_some() {
            self.load_current(true, cx);
        }
    }

    /// Lit un fichier de la bibliothèque : depuis la file s'il y est déjà, sinon
    /// ajouté juste après la piste en cours.
    pub(in crate::shell) fn play_library_index(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if !self.can_pick_tracks() {
            return;
        }
        let id = index.to_string();
        let existing = self
            .queue
            .tracks()
            .iter()
            .position(|t| t.provider == ProviderId::Local && t.id == id);
        match existing {
            Some(i) => self.play_queue_index(i, cx),
            None => {
                // Insérée juste après la piste en cours (ou en tête) : `advance` y va.
                self.queue.insert_next(TrackRef::new(ProviderId::Local, id));
                self.queue.advance();
                self.load_current(true, cx);
            }
        }
    }

    pub(in crate::shell) fn toggle_play(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let cmd = if self.is_playing() {
            mixtape_sync::Command::Pause
        } else {
            mixtape_sync::Command::Resume
        };
        if self.listen_intercept(cmd, cx) {
            return;
        }
        let Some(player) = self.player.clone() else {
            return;
        };
        match self.status.as_ref().map(|s| s.state.clone()) {
            Some(PlaybackState::Playing | PlaybackState::Loading) => player.pause(),
            Some(PlaybackState::Paused) => player.play(),
            // Rien de chargé, ou piste terminée : on (re)lance la piste en cours.
            _ => {
                if self.queue.current().is_none() {
                    self.queue.advance();
                }
                self.load_current(true, cx);
            }
        }
        let status = player.status();
        let now = std::time::Instant::now();
        // Pause, reprise ou rechargement : l'horloge repart de la position lue.
        self.clock.observe(status.position.as_millis() as u64, false, now);
        self.status = Some(status);
        self.status_at = now;
        cx.notify();
    }

    pub(in crate::shell) fn next(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.listen_intercept(mixtape_sync::Command::Skip, cx) {
            return;
        }
        if self.queue.advance().is_some() {
            self.load_current(self.is_playing() || self.status.is_none(), cx);
        }
    }

    /// Comme les lecteurs habituels : retour au début d'abord, puis piste précédente.
    pub(in crate::shell) fn previous(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.listen_intercept(mixtape_sync::Command::Previous, cx) {
            return;
        }
        let position = self.status.as_ref().map_or(Duration::ZERO, |s| s.position);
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
        // Piste terminée : le moteur n'a plus de flux à repositionner. On la
        // recharge et on saute à la position demandée, au lieu de la rejouer
        // depuis le début (ou de ne rien faire).
        let ended = self.resolving.is_none()
            && self.status.as_ref().is_some_and(|s| s.state == PlaybackState::Ended);
        if ended && let Some(track) = self.queue.current().cloned() {
            let ms = position.as_millis() as u64;
            self.resume_at = (ms > 0).then_some((track, ms));
            self.load_current(true, cx);
            return;
        }
        if let Some(player) = &self.player {
            player.seek(position);
            // Affichage immédiat, avant que le moteur confirme.
            if let Some(s) = &mut self.status {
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
        self.volume = volume;
        if let Some(player) = &self.player {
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
            match (self.queue.current().is_some(), &self.player) {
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

    /// Ouvre le sélecteur de fichiers du système.
    pub(in crate::shell) fn open_files(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(t!("files-prompt").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                let _ = this.update(cx, |shell, cx| shell.add_paths(paths, cx));
            }
        })
        .detach();
    }

    /// Ajoute des fichiers (ou dossiers) : analyse en arrière-plan, puis file de lecture.
    pub fn add_paths(
        &mut self,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        // Fichiers JSON : export de données Spotify, pour l'import.
        let (json, paths): (Vec<PathBuf>, Vec<PathBuf>) = paths
            .into_iter()
            .partition(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")));
        if !json.is_empty() {
            self.import_files(json, cx);
        }
        // Listes .m3u : playlist locale (liens) et file (fichiers).
        let (m3u, paths): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8"))
        });
        if !m3u.is_empty() {
            self.import_m3u(m3u, cx);
        }
        let files = library::collect_audio_files(&paths);
        if files.is_empty() {
            return;
        }
        let count = files.len();
        self.analyzing += count;
        cx.notify();
        let unknown = t!("track-unknown-artist");
        let task = cx.background_executor().spawn(async move {
            files
                .into_iter()
                .filter_map(|path| {
                    let info = mixtape_audio::probe(&SourceSpec::File(path.clone())).ok()?;
                    Some(LocalTrack::new(path, info, &unknown))
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let tracks = task.await;
            let _ = this.update(cx, |shell, cx| {
                // Tous les fichiers annoncés sont traités, lisibles ou non.
                shell.analyzing = shell.analyzing.saturating_sub(count);
                let start_playing = shell.queue.current().is_none();
                for track in tracks {
                    shell.library.push(track);
                    let id = (shell.library.len() - 1).to_string();
                    shell.queue.push(TrackRef::new(ProviderId::Local, id));
                }
                if start_playing && shell.queue.advance().is_some() {
                    shell.load_current(true, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Bandeaux d'erreur au-dessus de la page.
    pub(in crate::shell) fn banners(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(self.update_banner(cx));
        out.extend(self.offline_banner(cx));
        out.extend(self.service_banner(cx));
        out.extend(self.match_banner(cx));
        if let Some(e) = &self.audio_error {
            out.push(
                Banner::new(Tone::Danger, t!("audio-unavailable"))
                    .description(e.clone())
                    .into_any_element(),
            );
        }
        if let Some(e) = &self.playback_error {
            out.push(
                Banner::new(Tone::Warning, t!("playback-error"))
                    .description(e.clone())
                    .action(Button::new("skip-error").label(t!("player-next")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.playback_error = None;
                            this.next(cx);
                        }),
                    ))
                    .into_any_element(),
            );
        }
        if let Some(e) = &self.settings_error {
            out.push(
                Banner::new(Tone::Warning, t!("sc-save-failed", error = e.clone()))
                    .action(Button::new("settings-error-close").label(t!("dialog-close")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.settings_error = None;
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
            );
        }
        out
    }

    /// Enregistre les réglages ; un échec s'affiche en bandeau au lieu d'être ignoré.
    pub(in crate::shell) fn persist_settings(&mut self) {
        self.settings_error = self.settings.save().err();
    }

    // ------------------------------------------------------------ Reprise

    /// Remet en file la dernière piste jouée, chargée en pause ; la position
    /// est rendue une fois le flux ouvert (voir [`Self::apply_resume_position`]).
    fn restore_session(
        &mut self,
        saved: crate::resume::Resume,
        cx: &mut Context<Self>,
    ) {
        self.resume_saved = Some(saved.clone());
        let Some(mixtape_sync::Track(track)) = saved.track else {
            return;
        };
        if self.queue.current().is_some() || !track.provider.is_shareable() {
            return;
        }
        self.ensure_catalog(&track);
        self.queue.add_to_queue(track.clone());
        if self.queue.advance().is_some() {
            self.resume_at = (saved.position_ms > 0).then_some((track, saved.position_ms));
            self.load_current(false, cx);
            cx.notify();
        }
    }

    /// Piste reprise : saute à la position enregistrée dès que le moteur l'a
    /// ouverte. Abandonné si l'utilisateur est passé à autre chose.
    fn apply_resume_position(&mut self) {
        let Some((track, ms)) = &self.resume_at else {
            return;
        };
        if !self.queue.current().is_some_and(|c| c.same_track(track)) {
            self.resume_at = None;
            return;
        }
        let Some(status) = self.status.as_ref().filter(|_| self.resolving.is_none()) else {
            return;
        };
        if !matches!(status.state, PlaybackState::Paused | PlaybackState::Playing) {
            return;
        }
        let Some(player) = &self.player else { return };
        // Jamais au-delà de la fin : la piste se terminerait aussitôt.
        let end = status.duration.map_or(u64::MAX, |d| d.as_millis() as u64);
        player.seek(Duration::from_millis((*ms).min(end.saturating_sub(2_000))));
        self.resume_at = None;
    }

    /// Ce qu'il faut rendre au prochain lancement.
    fn resume_state(&self) -> crate::resume::Resume {
        let track = self.queue.current().and_then(|t| self.enrich(t));
        let position_ms = match &self.resume_at {
            // Position pas encore rendue : on garde celle enregistrée.
            Some((_, ms)) => *ms,
            None => self
                .status
                .as_ref()
                .filter(|_| track.is_some() && self.resolving.is_none())
                .map_or(0, |s| s.position.as_millis() as u64),
        };
        crate::resume::Resume {
            volume: self.volume,
            track: track.map(mixtape_sync::Track),
            position_ms,
        }
    }

    /// Écrit la reprise si elle a changé : toutes les 5 s au plus, ou tout de
    /// suite (`now`, à la fermeture).
    pub(in crate::shell) fn save_resume(
        &mut self,
        now: bool,
    ) {
        self.resume_ticks += 1;
        if !now && self.resume_ticks < 25 {
            return;
        }
        self.resume_ticks = 0;
        let state = self.resume_state();
        if self.resume_saved.as_ref() != Some(&state) {
            crate::resume::save(&state);
            self.resume_saved = Some(state);
        }
    }
}

/// Pas de rafraîchissement de la position affichée (barre de progression, temps).
const POSITION_STEP: Duration = Duration::from_millis(500);

/// Le nouvel état du moteur change-t-il quelque chose de visible ? Tout changement
/// d'état, de durée ou de piste, un saut de position (déplacement, reprise) ou une
/// progression d'au moins `step` depuis le dernier dessin.
fn needs_redraw(
    previous: Option<&Status>,
    next: &Status,
    drawn_position: Duration,
    step: Duration,
) -> bool {
    let Some(previous) = previous else {
        return true;
    };
    if previous.state != next.state
        || previous.duration != next.duration
        || previous.info != next.info
    {
        return true;
    }
    next.position < drawn_position || next.position.saturating_sub(drawn_position) >= step
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mixtape_audio::{PlaybackState, Status, TrackInfo};

    // Pas de `use super::*` : il ramènerait la macro `gpui::test`, qui masque `#[test]`.
    use super::{POSITION_STEP, needs_redraw};

    fn status(
        state: PlaybackState,
        position_ms: u64,
    ) -> Status {
        Status {
            state,
            position: Duration::from_millis(position_ms),
            duration: Some(Duration::from_secs(200)),
            info: TrackInfo::default(),
        }
    }

    #[test]
    fn first_status_is_drawn() {
        assert!(needs_redraw(
            None,
            &status(PlaybackState::Playing, 0),
            Duration::ZERO,
            POSITION_STEP
        ));
    }

    #[test]
    fn small_progress_does_not_redraw() {
        let before = status(PlaybackState::Playing, 1_000);
        let after = status(PlaybackState::Playing, 1_200);
        assert!(!needs_redraw(Some(&before), &after, Duration::from_millis(1_000), POSITION_STEP));
    }

    #[test]
    fn progress_redraws_every_half_second() {
        let before = status(PlaybackState::Playing, 1_400);
        let after = status(PlaybackState::Playing, 1_600);
        assert!(needs_redraw(Some(&before), &after, Duration::from_millis(1_000), POSITION_STEP));
    }

    #[test]
    fn full_player_follows_every_reading() {
        let before = status(PlaybackState::Playing, 1_000);
        let after = status(PlaybackState::Playing, 1_200);
        assert!(needs_redraw(Some(&before), &after, Duration::from_millis(1_000), Duration::ZERO));
    }

    #[test]
    fn state_change_redraws_at_once() {
        let before = status(PlaybackState::Playing, 1_000);
        let after = status(PlaybackState::Paused, 1_000);
        assert!(needs_redraw(Some(&before), &after, Duration::from_millis(1_000), POSITION_STEP));
    }

    #[test]
    fn seeking_backwards_redraws() {
        let before = status(PlaybackState::Playing, 90_000);
        let after = status(PlaybackState::Playing, 12_000);
        assert!(needs_redraw(Some(&before), &after, Duration::from_millis(90_000), POSITION_STEP));
    }
}
