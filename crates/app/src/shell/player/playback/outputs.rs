//! Audio output devices: listing, choice and switching.

use super::*;

impl AppShell {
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

    pub(super) fn output_switched(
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
}
