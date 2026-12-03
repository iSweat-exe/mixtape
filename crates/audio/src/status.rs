//! Types the player shares with the UI, identical on desktop and in the browser.

use std::time::Duration;

use crate::TrackInfo;

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackState {
    Idle,
    Loading,
    Playing,
    Paused,
    /// Track finished (the next one has not started yet).
    Ended,
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: PlaybackState,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub info: TrackInfo,
}

/// Events the UI must handle (e.g. advancing to the next track).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// The track loaded by command `load_id` has ended.
    Ended {
        load_id: u64,
    },
    Failed {
        load_id: u64,
        message: String,
    },
    /// The audio output reported an error (e.g. device unplugged).
    OutputError(String),
    /// The track opened ahead with `preload` took over from the previous one (crossfade or
    /// gapless): the queue moves on without a new `load`.
    Advanced {
        load_id: u64,
    },
    /// The track opened ahead could not be opened: the next one will be loaded normally.
    PreloadFailed {
        load_id: u64,
        message: String,
    },
}
