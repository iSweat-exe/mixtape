use std::time::Duration;

use mixtape_audio::{Player, PlayerEvent, SourceSpec, Status};
use mixtape_userdata::settings::AudioSettings;

/// The audio output, as the controller needs it.
pub trait Output: Send {
    /// Starts a source; returns the identifier its events will carry.
    fn load(
        &self,
        spec: SourceSpec,
        hint: Option<Duration>,
    ) -> u64;
    /// Opens the source that follows the current one, so that it comes without a gap or with
    /// the crossfade. `None` where the output cannot.
    fn preload(
        &self,
        _spec: SourceSpec,
        _hint: Option<Duration>,
    ) -> Option<u64> {
        None
    }
    /// Forgets the source opened ahead.
    fn cancel_preload(&self) {}
    fn play(&self);
    fn pause(&self);
    fn stop(&self);
    fn seek(
        &self,
        position: Duration,
    );
    fn set_volume(
        &self,
        volume: f32,
    );
    /// Applies crossfade, equalizer, loudness, speed and pitch.
    fn configure(
        &self,
        _audio: &AudioSettings,
    ) {
    }
    /// Levels from 0 to 1, bass to treble, of what is being heard.
    fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        vec![0.0; bands]
    }
    fn status(&self) -> Status;
    fn poll_events(&self) -> Vec<PlayerEvent>;
}

impl Output for Player {
    fn load(
        &self,
        spec: SourceSpec,
        hint: Option<Duration>,
    ) -> u64 {
        self.load_hinted(spec, false, hint)
    }

    fn preload(
        &self,
        spec: SourceSpec,
        hint: Option<Duration>,
    ) -> Option<u64> {
        Some(self.preload_hinted(spec, hint))
    }

    fn cancel_preload(&self) {
        Player::cancel_preload(self);
    }

    fn play(&self) {
        Player::play(self);
    }

    fn pause(&self) {
        Player::pause(self);
    }

    fn stop(&self) {
        Player::stop(self);
    }

    fn seek(
        &self,
        position: Duration,
    ) {
        Player::seek(self, position);
    }

    fn set_volume(
        &self,
        volume: f32,
    ) {
        Player::set_volume(self, volume);
    }

    fn configure(
        &self,
        audio: &AudioSettings,
    ) {
        self.set_crossfade(audio.crossfade_length());
        self.set_normalization(audio.normalize);
        self.set_tuning(audio.tuning());
        self.set_equalizer(audio.equalizer.engine());
        self.set_limiter(audio.limiter);
    }

    fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        Player::spectrum(self, bands)
    }

    fn status(&self) -> Status {
        Player::status(self)
    }

    fn poll_events(&self) -> Vec<PlayerEvent> {
        Player::poll_events(self)
    }
}
