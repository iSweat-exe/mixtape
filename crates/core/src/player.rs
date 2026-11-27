//! État du lecteur, tel que l'interface l'affiche.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Playback {
    #[default]
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerState {
    pub playback: Playback,
    pub position_ms: u64,
    /// Volume linéaire entre 0.0 et 1.0.
    pub volume: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            playback: Playback::Stopped,
            position_ms: 0,
            volume: 1.0,
        }
    }
}

impl PlayerState {
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_nan() {
            0.0
        } else {
            volume.clamp(0.0, 1.0)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_is_clamped() {
        let mut s = PlayerState::default();
        s.set_volume(1.5);
        assert_eq!(s.volume, 1.0);
        s.set_volume(-1.0);
        assert_eq!(s.volume, 0.0);
        s.set_volume(f32::NAN);
        assert_eq!(s.volume, 0.0);
    }
}
