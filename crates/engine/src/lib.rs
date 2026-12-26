//! What the application does when music is searched and played, without any screen.
//!
//! [`Controller`] is a state machine: commands change it and may return a [`Job`], the slow
//! part (network) that the caller runs on its own thread and hands back to
//! [`Controller::finish`]. Nothing here blocks, so it can be tested without a sound card or
//! a network.

mod account;
mod activity;
mod browse;
mod controller;
mod desk;
mod group_radio;
mod import;
mod listening;
mod m3u;
mod next_up;
mod notices;
mod output;
mod pairing;
mod playlists;
mod services;
mod session;
mod snapshot;
mod spotify;
mod tools;
mod update;

pub use account::{
    YOUTUBE_MUSIC_URL, YOUTUBE_SIGN_IN_URL, is_youtube_session, save_youtube_session,
};
pub use activity::ActivityDto;
pub use browse::{
    AccountLibrary, EpisodesDto, LikedTrack, LyricLine, LyricsDto, Page, PodcastDto, SearchPage,
    Shelf, Shelves, Tile, lyrics,
};
pub use controller::{Controller, Job, ResumePoints};
pub use desk::{
    Desk, Entry, EpisodeDto, Follow, HistoryPage, RADIO_BATCH, Ranked, network_from_input,
};
pub use group_radio::RadioRequest;
pub use import::{ImportDto, ImportNames, ImportSearch, Importer};
pub use listening::{Ask, FriendDto, ListenDto, ListenInviteDto, ListenNotice, Listener};
pub use m3u::parse_m3u;
pub use mixtape_provider_ytmusic::parse::is_podcast;
pub use mixtape_provider_ytmusic::{ScriptRunner, set_script_runner};
pub use mixtape_userdata::history::Listen;
pub use mixtape_userdata::podcasts::Show;
pub use next_up::Tastes;
pub use notices::{Connection, Feed, Notice, Watcher};
pub use output::Output;
pub use pairing::{Offer, OfferStatus, apply_pairing, pairing_bundle, receive as receive_pairing};
pub use playlists::{
    AdditionDto, AuthorDto, MemberDto, OfferDto, OwnDeviceDto, PeerDto, PlaylistDto,
    PlaylistSummaryDto, Playlists,
};
pub use services::{Catalog, Resolved, Services};
pub use session::Session;
pub use snapshot::{Choice, Snapshot, TrackDto, provider_from_str};
pub use spotify::{
    SPOTIFY_PLAYS, SpotifyLibrary, SpotifyPlaylistDto, SpotifyStatus, spotify_sign_in,
    spotify_sign_out,
};
pub use tools::{PlaybackTools, install_playback_tools, playback_tools};
pub use update::{NewVersion, check_update};
