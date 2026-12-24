//! What the application does when music is searched and played, without any screen.
//!
//! [`Controller`] is a state machine: commands change it and may return a [`Job`], the slow
//! part (network) that the caller runs on its own thread and hands back to
//! [`Controller::finish`]. Nothing here blocks, so it can be tested without a sound card or
//! a network.

mod account;
mod browse;
mod controller;
mod desk;
mod notices;
mod output;
mod playlists;
mod services;
mod session;
mod snapshot;
mod tools;
mod update;

pub use account::{
    YOUTUBE_MUSIC_URL, YOUTUBE_SIGN_IN_URL, is_youtube_session, save_youtube_session,
};
pub use update::{COMPUTER_TAG, NewVersion, PHONE_TAG, check_update};
pub use browse::{
    AccountLibrary, LikedTrack, LyricLine, LyricsDto, Page, SearchPage, Shelf, Shelves, Tile,
    lyrics,
};
pub use controller::{Controller, Job};
pub use desk::{Desk, Entry, HistoryPage, RADIO_BATCH, Ranked, network_from_input};
pub use notices::{Connection, Feed, Notice, Watcher};
pub use output::Output;
pub use playlists::{AdditionDto, MemberDto, PlaylistDto, PlaylistSummaryDto, Playlists};
pub use services::{Catalog, Resolved, Services};
pub use session::Session;
pub use snapshot::{Choice, Snapshot, TrackDto, provider_from_str};
pub use tools::{PlaybackTools, install_playback_tools, playback_tools};
