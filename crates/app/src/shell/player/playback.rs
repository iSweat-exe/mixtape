//! Playback: link between the queue (`mixtape-core`), the engine (`mixtape-audio`) and the UI.
//! All playback actions go through here.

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

/// Track shown by the player bar.
#[derive(Debug, Clone)]
pub(in crate::shell) struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub provider: ProviderId,
    pub monogram: String,
    pub color: mixtape_theme::Color,
    pub image: Option<PathBuf>,
    pub album: Option<String>,
    /// Original service when the track is replayed elsewhere as a fallback.
    pub fallback_from: Option<ProviderId>,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub playing: bool,
}

/// What is needed to display a queue track, local or from a service.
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

/// Source the engine can decode, from what a provider returns.
pub(in crate::shell) fn to_spec(source: AudioSource) -> Result<SourceSpec, String> {
    match source {
        AudioSource::Http { url, headers } => Ok(SourceSpec::Http { url, headers }),
        AudioSource::Hls { url, headers, container } => {
            Ok(SourceSpec::Hls { url, headers, container })
        }
        AudioSource::Media { reader, len, container } => Ok(SourceSpec::Media {
            // Two `ReadSeek` traits (provider, engine): the box implements both.
            media: mixtape_audio::MediaHandle::new(Box::new(reader), len),
            container,
        }),
        AudioSource::Reader(_) => Err("unsupported source".into()),
    }
}

/// Random index in `0..len` (0 if empty), drawn from the clock.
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
            .and_then(|i| self.lib.library.get(i))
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
        let remote =
            self.services.catalog.get(&track.id).filter(|r| r.provider == track.provider)?;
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

    /// Is the current track liked?
    pub(in crate::shell) fn is_liked(&self) -> bool {
        self.queue.current().is_some_and(|t| self.likes.contains(t))
    }

    /// Heart button: likes the current track (with its metadata and cover), or unlikes it.
    pub(in crate::shell) fn toggle_like(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.queue.current().cloned() else {
            return;
        };
        let Some(track) = self.enrich(&current) else {
            self.playback.playback_error = Some(t!("like-local-unsupported"));
            cx.notify();
            return;
        };
        self.ensure_catalog(&track);
        if let Err(e) = self.likes.toggle(track) {
            self.settings_error = Some(e);
        }
        cx.notify();
    }

    /// IDs of liked tracks: local ones first, then YouTube Music and Spotify, without duplicates.
    pub(in crate::shell) fn liked_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.likes.tracks().iter().map(|t| t.id.clone()).collect();
        if let Some(crate::shell::ytmusic::View::Ready(lib)) = &self.browse.library {
            ids.extend(lib.liked.iter().map(|s| s.video_id.clone()));
        }
        if let Some(crate::shell::ytmusic::View::Ready(lib)) = &self.services.spotify_state.library
        {
            ids.extend(lib.liked.iter().cloned());
        }
        let mut seen = std::collections::HashSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        ids
    }

    pub(in crate::shell) fn is_playing(&self) -> bool {
        self.playback.resolving.is_some()
            || matches!(
                self.playback.status.as_ref().map(|s| &s.state),
                Some(PlaybackState::Playing | PlaybackState::Loading)
            )
    }

    pub(in crate::shell) fn now_playing(&self) -> Option<NowPlaying> {
        let track = self.display(self.queue.current()?)?;
        // Stream being resolved: no engine state for this track yet.
        let status = self.playback.status.as_ref().filter(|_| self.playback.resolving.is_none());
        let duration_ms = status
            .and_then(|s| s.duration)
            .map(|d| d.as_millis() as u64)
            .filter(|&d| d > 0)
            .unwrap_or(track.duration_ms);
        // Track replayed as a fallback: show the service that actually plays it.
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

    /// The audio output is open (or could not be).
    pub(in crate::shell) fn audio_opened(
        &mut self,
        result: Result<Player, mixtape_audio::Error>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(player) => {
                player.set_volume(self.playback.volume);
                self.playback.player = Some(player);
                self.apply_audio_settings();
            }
            Err(e) => {
                tracing::error!("audio output: {e}");
                self.playback.audio_error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    /// Sends the audio settings (equalizer, crossfade, loudness, speed and pitch) to the engine.
    pub(in crate::shell) fn apply_audio_settings(&self) {
        let Some(player) = &self.playback.player else {
            return;
        };
        let a = &self.settings.audio;
        player.set_equalizer(a.equalizer.engine());
        player.set_limiter(a.limiter);
        player.set_normalization(a.normalize);
        player.set_crossfade(a.crossfade_length());
        player.set_tuning(a.tuning());
    }

    /// Re-reads the system's audio outputs (when the dialog opens).
    pub(in crate::shell) fn refresh_outputs(&mut self) {
        self.playback.outputs = mixtape_audio::output_devices();
    }

    /// Rank of the output in use in `outputs`: the chosen one, otherwise the default.
    pub(in crate::shell) fn selected_output(&self) -> Option<usize> {
        let wanted = self.settings.audio.output.as_deref();
        self.playback
            .outputs
            .iter()
            .position(|d| Some(d.name.as_str()) == wanted)
            .or_else(|| self.playback.outputs.iter().position(|d| d.is_default))
    }

    /// Switches playback to output `index` of `outputs`: the engine is reopened on this device
    /// (in the background, as at launch), then the current track resumes at the same position,
    /// playing or paused as before.
    pub(in crate::shell) fn pick_output(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(device) = self.playback.outputs.get(index).cloned() else {
            return;
        };
        if self.selected_output() == Some(index) {
            return;
        }
        self.settings.audio.output = (!device.is_default).then(|| device.name.clone());
        self.persist_settings();
        let was_playing = self.is_playing();
        let position_ms =
            self.playback.status.as_ref().map_or(0, |s| s.position.as_millis() as u64);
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
                player.set_volume(self.playback.volume);
                if let Some(old) = self.playback.player.replace(player) {
                    old.stop();
                }
                self.apply_audio_settings();
                self.playback.audio_error = None;
                if let Some(track) = self.queue.current().cloned() {
                    self.resume.resume_at = (position_ms > 0).then_some((track, position_ms));
                    self.load_current(was_playing, cx);
                }
            }
            Err(e) => {
                tracing::error!("audio output: {e}");
                self.playback.audio_error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    /// Reads the engine state and handles the end of track.
    #[allow(clippy::cognitive_complexity, reason = "playback state machine")]
    pub(in crate::shell) fn tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        // File dragged out of the window without being dropped: the veil disappears.
        if self
            .drag
            .file_over
            .is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(500))
        {
            self.drag.file_over = None;
            cx.notify();
        }
        self.notices_tick(cx);
        self.lastfm_tick(cx);
        self.os_controls_tick(cx);
        self.sync_visuals(cx);
        self.sync_presence();
        self.sharing_tick(cx);
        self.ytdlp_tick(cx);
        // Liked tracks: catalog entries to read and display them.
        if !self.likes_cataloged {
            self.likes_cataloged = true;
            for t in self.likes.tracks().to_vec() {
                self.ensure_catalog(&t);
            }
        }
        // Result banners: they clear themselves after a few seconds.
        let [social_fade, sharing_fade] = &mut self.banner_fade;
        if social_fade.expire(&mut self.social.message)
            | sharing_fade.expire(&mut self.sharing.message)
        {
            cx.notify();
        }
        // Last track of the previous launch, paused at its position.
        // Waits for the audio output to open (or fail) before loading the track.
        if (self.playback.player.is_some() || self.playback.audio_error.is_some())
            && let Some(saved) = self.resume.restore.take()
        {
            self.restore_session(saved, cx);
        }
        self.apply_resume_position();
        self.save_resume(false);
        // Covers seen on screen but not yet cached.
        for url in self.artwork.take_wanted() {
            self.ensure_artwork(&url, cx);
        }
        for (provider, id) in self.artwork.take_meta_wanted() {
            self.resolve_artwork(provider, id, cx);
        }
        for query in self.artwork.take_artist_wanted() {
            self.resolve_artist_photo(query, cx);
        }
        let Some(player) = self.playback.player.clone() else {
            return;
        };
        for event in player.poll_events() {
            match event {
                PlayerEvent::Ended { load_id } if load_id == self.playback.current_load => {
                    if self.queue.advance_auto().is_some() {
                        self.load_current(true, cx);
                    }
                }
                PlayerEvent::Failed { load_id, message }
                    if load_id == self.playback.current_load =>
                {
                    tracing::warn!(load_id, "playback failed: {message}");
                    self.playback.playback_error = Some(message);
                }
                PlayerEvent::Advanced { load_id } => self.preload_advanced(load_id, cx),
                PlayerEvent::PreloadFailed { load_id, message } => {
                    tracing::debug!(load_id, "preload failed: {message}");
                    self.preload_failed(load_id);
                }
                PlayerEvent::OutputError(message) => {
                    tracing::error!("audio output: {message}");
                    self.playback.audio_error = Some(message);
                    cx.notify();
                }
                _ => {}
            }
        }
        self.observe_status(player.status(), cx);
        self.preload_tick(cx);
        self.listening_tick(cx);
        self.radio_tick(cx);
    }

    /// Records the engine's playback and redraws if something visible changes.
    fn observe_status(
        &mut self,
        status: Status,
        cx: &mut Context<Self>,
    ) {
        if self.playback.status.as_ref() != Some(&status) {
            // Always recorded (the position feeds extrapolation and resume), but the UI is only
            // redrawn if something visible changes: otherwise each tick (5 per second) would
            // rebuild the whole page for nothing.
            // Full-screen player open: the lyrics follow each engine read.
            let step = if self.full_player.is_some() { Duration::ZERO } else { POSITION_STEP };
            let redraw = needs_redraw(
                self.playback.status.as_ref(),
                &status,
                self.playback.drawn_position,
                step,
            );
            if redraw {
                self.playback.drawn_position = status.position;
            }
            let now = std::time::Instant::now();
            self.playback.clock.observe(
                status.position.as_millis() as u64,
                matches!(status.state, PlaybackState::Playing),
                now,
            );
            self.playback.status = Some(status);
            self.playback.status_at = now;
            if redraw {
                cx.notify();
            }
        }
    }

    /// Length of the current track as the service gives it: the crossfade needs it when the
    /// stream does not tell.
    pub(in crate::shell) fn duration_hint(&self) -> Option<Duration> {
        let track = self.queue.current()?;
        let ms = self.display(track)?.duration_ms;
        (ms > 0).then(|| Duration::from_millis(ms))
    }

    /// Sends the queue's current track to the engine.
    pub(in crate::shell) fn load_current(
        &mut self,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if self.guest_wants_track(cx) {
            return;
        }
        let (Some(player), Some(track)) =
            (self.playback.player.clone(), self.queue.current().cloned())
        else {
            return;
        };
        self.playback.playback_error = None;
        self.clear_preload();
        self.playback.resolve_generation += 1;
        let generation = self.playback.resolve_generation;

        if let Some(path) = self.local_track(&track).map(|l| l.path.clone()) {
            self.playback.resolving = None;
            self.playback.current_load =
                player.load_hinted(SourceSpec::File(path), !autoplay, self.duration_hint());
            cx.notify();
            return;
        }
        self.services.pending_match = None;
        match track.provider {
            ProviderId::SoundCloud if self.provider_usable(ProviderId::SoundCloud) => {
                let soundcloud = self.services.soundcloud.clone();
                let id = track.id.parse::<u64>().unwrap_or_default();
                // Protected title (encrypted streams) or no readable stream: try its YouTube Music
                // equivalent rather than failing.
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
            // Service not connected (or playback not yet supported): fallback.
            _ => self.load_via_fallback(track, generation, autoplay, cx),
        }
    }

    /// Asks the service for the stream URL in the background, then sends it to the engine.
    pub(in crate::shell) fn resolve_and_load(
        &mut self,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
        resolve: impl FnOnce() -> Result<AudioSource, String> + Send + 'static,
    ) {
        self.resolve_and_load_with_fallback(generation, autoplay, cx, None, resolve);
    }

    /// Like `resolve_and_load`, but if the service fails and `fallback` is given, looks for this
    /// track's equivalent on YouTube Music.
    pub(in crate::shell) fn resolve_and_load_with_fallback(
        &mut self,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
        fallback: Option<TrackRef>,
        resolve: impl FnOnce() -> Result<AudioSource, String> + Send + 'static,
    ) {
        let Some(player) = self.playback.player.clone() else {
            return;
        };
        player.stop();
        self.playback.resolving = Some(generation);
        cx.notify();
        let task = cx.background_executor().spawn(async move { resolve().and_then(to_spec) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                // Another track was requested in the meantime.
                if shell.playback.resolve_generation != generation {
                    return;
                }
                shell.playback.resolving = None;
                match result {
                    Ok(spec) => {
                        shell.playback.current_load =
                            player.load_hinted(spec, !autoplay, shell.duration_hint());
                    }
                    Err(e) if fallback.is_some() => {
                        tracing::warn!("stream not found: {e}; looking for an equivalent");
                        if let Some(track) = fallback {
                            shell.load_via_fallback(track, generation, autoplay, cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("stream not found: {e}");
                        // `yt-dlp` missing: dialog instead of an error.
                        shell.playback.playback_error = shell.playback_failure(e, cx);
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

    /// Plays a library file: from the queue if it is already there, otherwise added right after
    /// the current track.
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
                // Inserted right after the current track (or at the head): `advance` goes there.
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
            mixtape_p2p::Command::Pause
        } else {
            mixtape_p2p::Command::Resume
        };
        if self.listen_intercept(cmd, cx) {
            return;
        }
        let Some(player) = self.playback.player.clone() else {
            return;
        };
        match self.playback.status.as_ref().map(|s| s.state.clone()) {
            Some(PlaybackState::Playing | PlaybackState::Loading) => player.pause(),
            Some(PlaybackState::Paused) => player.play(),
            // Nothing loaded, or track ended: (re)start the current track.
            _ => {
                if self.queue.current().is_none() {
                    self.queue.advance();
                }
                self.load_current(true, cx);
            }
        }
        let status = player.status();
        let now = std::time::Instant::now();
        // Pause, resume or reload: the clock restarts from the read position.
        self.playback.clock.observe(status.position.as_millis() as u64, false, now);
        self.playback.status = Some(status);
        self.playback.status_at = now;
        cx.notify();
    }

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

    /// Opens the system's file picker.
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

    /// Adds files (or folders): analyzed in the background, then into the play queue.
    pub fn add_paths(
        &mut self,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        // JSON files: Spotify data export, for import.
        let (json, paths): (Vec<PathBuf>, Vec<PathBuf>) = paths
            .into_iter()
            .partition(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")));
        if !json.is_empty() {
            self.import_files(json, cx);
        }
        // .m3u lists: local playlist (links) and queue (files).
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
        self.lib.analyzing += count;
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
                // Every announced file is processed, readable or not.
                shell.lib.analyzing = shell.lib.analyzing.saturating_sub(count);
                let start_playing = shell.queue.current().is_none();
                for track in tracks {
                    shell.lib.library.push(track);
                    let id = (shell.lib.library.len() - 1).to_string();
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

    /// Error banners above the page.
    pub(in crate::shell) fn banners(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        out.extend(self.update_banner(cx));
        out.extend(self.offline_banner(cx));
        out.extend(self.service_banner(cx));
        out.extend(self.match_banner(cx));
        if let Some(e) = &self.playback.audio_error {
            out.push(
                Banner::new(Tone::Danger, t!("audio-unavailable"))
                    .description(e.clone())
                    .into_any_element(),
            );
        }
        if let Some(e) = &self.playback.playback_error {
            out.push(
                Banner::new(Tone::Warning, t!("playback-error"))
                    .description(e.clone())
                    .action(Button::new("skip-error").label(t!("player-next")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.playback.playback_error = None;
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

    /// Saves the settings; a failure shows as a banner instead of being ignored.
    pub(in crate::shell) fn persist_settings(&mut self) {
        self.settings_error = self.settings.save().err();
    }

    /// Requeues the last played track, loaded paused; the position is applied once the stream
    /// is open (see [`Self::apply_resume_position`]).
    fn restore_session(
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
    fn apply_resume_position(&mut self) {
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
    fn resume_state(&self) -> crate::resume::Resume {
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

/// Refresh interval of the displayed position (progress bar, time).
const POSITION_STEP: Duration = Duration::from_millis(500);

/// Does the new engine state change anything visible? Any change of state, duration or track,
/// a position jump (seek, resume), or progress of at least `step` since the last draw.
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

    // No `use super::*`: it would bring in the `gpui::test` macro, which shadows `#[test]`.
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
