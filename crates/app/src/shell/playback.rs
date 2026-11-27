//! Lecture : lien entre la file (`mixtape-core`), le moteur (`mixtape-audio`) et
//! l'interface. Toutes les actions de lecture passent par ici.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_audio::{PlaybackState, PlayerEvent, SourceSpec};
use mixtape_core::{ProviderId, TrackRef};
use mixtape_ui::components::{Banner, Button, Tone};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;

use super::AppShell;
use crate::library::{self, LocalTrack};

/// Piste affichée par la barre de lecture.
#[derive(Debug, Clone)]
pub(super) struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub provider: ProviderId,
    pub monogram: String,
    pub color: mixtape_theme::Color,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub playing: bool,
}

impl AppShell {
    pub(super) fn local_track(&self, track: &TrackRef) -> Option<&LocalTrack> {
        (track.provider == ProviderId::Local)
            .then(|| track.id.parse::<usize>().ok())
            .flatten()
            .and_then(|i| self.library.get(i))
    }

    pub(super) fn is_playing(&self) -> bool {
        matches!(
            self.status.as_ref().map(|s| &s.state),
            Some(PlaybackState::Playing | PlaybackState::Loading)
        )
    }

    pub(super) fn now_playing(&self) -> Option<NowPlaying> {
        let track = self.local_track(self.queue.current()?)?;
        let status = self.status.as_ref();
        let duration_ms = status
            .and_then(|s| s.duration)
            .map(|d| d.as_millis() as u64)
            .filter(|&d| d > 0)
            .unwrap_or(track.duration_ms);
        Some(NowPlaying {
            title: track.title.clone(),
            artist: track.artist.clone(),
            provider: ProviderId::Local,
            monogram: track.monogram.clone(),
            color: track.color,
            duration_ms,
            position_ms: status.map_or(0, |s| s.position.as_millis() as u64),
            playing: self.is_playing(),
        })
    }

    /// Lit l'état du moteur et traite la fin de piste.
    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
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
                    self.playback_error = Some(message);
                }
                _ => {}
            }
        }
        let status = player.status();
        if self.status.as_ref() != Some(&status) {
            self.status = Some(status);
            cx.notify();
        }
    }

    /// Envoie la piste en cours de la file au moteur.
    fn load_current(&mut self, autoplay: bool, cx: &mut Context<Self>) {
        let (Some(player), Some(track)) = (self.player.clone(), self.queue.current().cloned())
        else {
            return;
        };
        let Some(local) = self.local_track(&track) else {
            return;
        };
        self.current_load = player.load(SourceSpec::File(local.path.clone()), !autoplay);
        self.liked = false;
        self.playback_error = None;
        cx.notify();
    }

    pub(super) fn play_queue_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.queue.jump_to(index).is_some() {
            self.load_current(true, cx);
        }
    }

    /// Lit un fichier de la bibliothèque : depuis la file s'il y est déjà, sinon
    /// ajouté juste après la piste en cours.
    pub(super) fn play_library_index(&mut self, index: usize, cx: &mut Context<Self>) {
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

    pub(super) fn toggle_play(&mut self, cx: &mut Context<Self>) {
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
        self.status = Some(player.status());
        cx.notify();
    }

    pub(super) fn next(&mut self, cx: &mut Context<Self>) {
        if self.queue.advance().is_some() {
            self.load_current(self.is_playing() || self.status.is_none(), cx);
        }
    }

    /// Comme les lecteurs habituels : retour au début d'abord, puis piste précédente.
    pub(super) fn previous(&mut self, cx: &mut Context<Self>) {
        let position = self.status.as_ref().map_or(Duration::ZERO, |s| s.position);
        if position > Duration::from_secs(3) {
            self.seek_to(Duration::ZERO, cx);
        } else if self.queue.back().is_some() {
            self.load_current(self.is_playing(), cx);
        }
    }

    pub(super) fn seek_ratio(&mut self, ratio: f32, cx: &mut Context<Self>) {
        if let Some(now) = self.now_playing() {
            let target = Duration::from_millis((f64::from(ratio) * now.duration_ms as f64) as u64);
            self.seek_to(target, cx);
        }
    }

    fn seek_to(&mut self, position: Duration, cx: &mut Context<Self>) {
        if let Some(player) = &self.player {
            player.seek(position);
            // Affichage immédiat, avant que le moteur confirme.
            if let Some(s) = &mut self.status {
                s.position = position;
            }
            cx.notify();
        }
    }

    pub(super) fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        self.volume = volume;
        if let Some(player) = &self.player {
            player.set_volume(volume);
        }
        cx.notify();
    }

    pub(super) fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        let on = !self.queue.shuffle();
        self.queue.set_shuffle(on, seed);
        cx.notify();
    }

    pub(super) fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        let next = self.queue.repeat().cycle();
        self.queue.set_repeat(next);
        cx.notify();
    }

    pub(super) fn remove_from_queue(&mut self, index: usize, cx: &mut Context<Self>) {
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

    pub(super) fn move_in_queue(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.queue.move_track(from, to);
        cx.notify();
    }

    /// Ouvre le sélecteur de fichiers du système.
    pub(super) fn open_files(&mut self, cx: &mut Context<Self>) {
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
    pub fn add_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let files = library::collect_audio_files(&paths);
        if files.is_empty() {
            return;
        }
        self.analyzing += files.len();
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
        let count = paths.len();
        cx.spawn(async move |this, cx| {
            let tracks = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.analyzing = shell.analyzing.saturating_sub(count.max(tracks.len()));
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
    pub(super) fn banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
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
        out
    }
}
