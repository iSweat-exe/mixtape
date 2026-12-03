//! Media keys and the system's now-playing panel (Windows' media overlay, MPRIS on Linux,
//! the Now Playing center on macOS).

use std::ffi::c_void;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

use super::{Command, NowPlaying, PlaybackState};

/// Link with the system's media controls.
pub struct Media {
    controls: MediaControls,
    /// What was last sent, to leave the system alone while nothing changes.
    shown: Option<(NowPlaying, PlaybackState)>,
}

impl std::fmt::Debug for Media {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Media").finish_non_exhaustive()
    }
}

/// Command a system event stands for, if any.
fn command_of(event: &MediaControlEvent) -> Option<Command> {
    Some(match event {
        MediaControlEvent::Play => Command::Play,
        MediaControlEvent::Pause => Command::Pause,
        MediaControlEvent::Toggle => Command::PlayPause,
        MediaControlEvent::Next => Command::Next,
        MediaControlEvent::Previous => Command::Previous,
        MediaControlEvent::Stop => Command::Stop,
        MediaControlEvent::Raise => Command::Show,
        MediaControlEvent::Quit => Command::Quit,
        _ => return None,
    })
}

impl Media {
    /// `window_handle` is the window's `HWND`, which Windows needs (ignored elsewhere).
    pub fn start(
        window_handle: Option<*mut c_void>,
        commands: std::sync::mpsc::Sender<Command>,
    ) -> Result<Self, String> {
        let mut controls = MediaControls::new(PlatformConfig {
            dbus_name: "mixtape",
            display_name: "Mixtape",
            hwnd: window_handle,
        })
        .map_err(|e| format!("{e:?}"))?;
        controls
            .attach(move |event| {
                if let Some(command) = command_of(&event) {
                    let _ = commands.send(command);
                }
            })
            .map_err(|e| format!("{e:?}"))?;
        Ok(Self { controls, shown: None })
    }

    /// Shows the current track and state in the system's panel; does nothing if unchanged.
    pub fn update(
        &mut self,
        track: &NowPlaying,
        state: PlaybackState,
    ) {
        let key = (track.clone(), state);
        // The position moves all the time: it is only worth sending when the state itself
        // changes, the system extrapolates it.
        let unchanged = self.shown.as_ref().is_some_and(|(t, s)| {
            t == track && std::mem::discriminant(s) == std::mem::discriminant(&state)
        });
        if unchanged {
            return;
        }
        self.shown = Some(key);
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(&track.title),
            artist: Some(&track.artist),
            album: track.album.as_deref(),
            cover_url: track.cover_url.as_deref(),
            duration: track.duration,
        });
        let progress = |p: Option<std::time::Duration>| p.map(MediaPosition);
        let playback = match state {
            PlaybackState::Stopped => MediaPlayback::Stopped,
            PlaybackState::Paused(p) => MediaPlayback::Paused { progress: progress(p) },
            PlaybackState::Playing(p) => MediaPlayback::Playing { progress: progress(p) },
        };
        let _ = self.controls.set_playback(playback);
    }
}

#[cfg(test)]
mod tests {
    use souvlaki::MediaControlEvent;

    use super::{Command, command_of};

    #[test]
    fn system_events_map_to_commands() {
        assert_eq!(command_of(&MediaControlEvent::Toggle), Some(Command::PlayPause));
        assert_eq!(command_of(&MediaControlEvent::Next), Some(Command::Next));
        assert_eq!(command_of(&MediaControlEvent::Previous), Some(Command::Previous));
        assert_eq!(command_of(&MediaControlEvent::Raise), Some(Command::Show));
        // Seeking and volume are not handled: ignored rather than guessed.
        assert_eq!(command_of(&MediaControlEvent::SetVolume(0.5)), None);
    }
}
