//! The computer's own controls: media keys and the system's now-playing panel, the
//! notification-area icon, and global shortcuts.
//!
//! All three turn what the user does outside the window into the same [`Command`]s, which the
//! interface reads on every tick with `poll`. Nothing here blocks: events come from system
//! callbacks or threads and are queued.

pub mod media;
pub mod shortcuts;
pub mod tray;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// What the user asked for from outside the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    /// Bring the window to the front.
    Show,
    Quit,
}

/// Queue of commands, filled by the system's callbacks.
#[derive(Debug)]
pub struct Inbox {
    tx: Sender<Command>,
    rx: Receiver<Command>,
}

impl Default for Inbox {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx }
    }
}

impl Inbox {
    /// Handle that system callbacks use to post commands.
    pub fn sender(&self) -> Sender<Command> {
        self.tx.clone()
    }

    /// Commands received since the last call, oldest first.
    pub fn poll(&self) -> Vec<Command> {
        self.rx.try_iter().collect()
    }
}

/// What is playing, as the system's panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub duration: Option<Duration>,
}

/// Playback state, with the position when it is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Paused(Option<Duration>),
    Playing(Option<Duration>),
}
