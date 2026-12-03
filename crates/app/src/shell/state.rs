//! State of `AppShell`, grouped by responsibility.
//!
//! `AppShell` is the single GPUI view of the window; these structs keep its fields from piling
//! up in one list. Fields are visible to the whole `shell` module, like those of `AppShell`.

use super::*;

/// The audio engine and what the player shows about it.
pub(in crate::shell) struct PlaybackState {
    pub(in crate::shell) player: Option<mixtape_audio::Player>,
    /// Why the audio output could not be opened.
    pub(in crate::shell) audio_error: Option<String>,
    /// Last playback error, shown as a banner.
    pub(in crate::shell) playback_error: Option<String>,
    pub(in crate::shell) status: Option<Status>,
    /// When `status` was read.
    pub(in crate::shell) status_at: std::time::Instant,
    /// Smoothed playback clock: word-by-word lyrics interpolate the position.
    pub(in crate::shell) clock: player::clock::PlayClock,
    /// Position shown at the last draw (see `needs_redraw`).
    pub(in crate::shell) drawn_position: Duration,
    /// ID of the last load sent to the engine.
    pub(in crate::shell) current_load: u64,
    /// Track whose stream failed and how many automatic recoveries were tried for it.
    pub(in crate::shell) recover: Option<(String, u8)>,
    /// Next track opened ahead in the engine (gapless / crossfade).
    pub(in crate::shell) preload: Option<player::preload::Preload>,
    /// Incremented for each preload request: a stale answer is dropped.
    pub(in crate::shell) preload_generation: u64,
    pub(in crate::shell) volume: f32,
    /// Stream resolution in progress (service track): request number.
    pub(in crate::shell) resolving: Option<u64>,
    pub(in crate::shell) resolve_generation: u64,
    /// Autoplay: a search is running, and the track it was started for.
    pub(in crate::shell) radio_busy: bool,
    pub(in crate::shell) radio_seed: Option<TrackRef>,
    /// System audio outputs, re-read when the dialog opens.
    pub(in crate::shell) outputs: Vec<mixtape_audio::OutputDevice>,
}

/// Playback resume across launches.
pub(in crate::shell) struct ResumeState {
    /// Resume state read at launch, applied on the first tick.
    pub(in crate::shell) restore: Option<crate::resume::Resume>,
    /// Position to restart from once the resumed track is loaded.
    pub(in crate::shell) resume_at: Option<(mixtape_core::TrackRef, u64)>,
    /// Last resume state written to disk, and ticks since.
    pub(in crate::shell) resume_saved: Option<crate::resume::Resume>,
    pub(in crate::shell) resume_ticks: u32,
}

/// Local files, user playlists and the library page view.
pub(in crate::shell) struct LibraryState {
    /// Files added by the user; the queue refers to them by index.
    pub(in crate::shell) library: Vec<LocalTrack>,
    /// Files being analyzed (tags, duration).
    pub(in crate::shell) analyzing: usize,
    /// User playlists (all held by the sharing node).
    pub(in crate::shell) playlists: Vec<LibPlaylist>,
    pub(in crate::shell) library_tab: LibraryTab,
    pub(in crate::shell) library_filter: LibraryFilter,
    pub(in crate::shell) library_list: bool,
    pub(in crate::shell) library_sort: usize,
    pub(in crate::shell) playlist_rows: Vec<PlaylistRow>,
    /// Seed for the banner cover draw: changes on each playlist open, stays fixed while viewing it.
    pub(in crate::shell) banner_seed: u64,
    pub(in crate::shell) selected_rows: BTreeSet<usize>,
    /// Playlists pinned to the top of the library.
    pub(in crate::shell) pinned: BTreeSet<usize>,
}

/// What was listened to: history and statistics.
pub(in crate::shell) struct ListenState {
    pub(in crate::shell) history_period: mixtape_userdata::history::Period,
    pub(in crate::shell) listen_history: mixtape_userdata::history::History,
    /// The listen being counted (history, scrobbles).
    pub(in crate::shell) listening: Option<player::listening::ListenTracker>,
    pub(in crate::shell) history: Vec<HistoryEvent>,
    /// History: hidden entries and per-playlist clearing.
    pub(in crate::shell) history_hidden: std::collections::HashSet<String>,
    pub(in crate::shell) history_cleared: HashMap<mixtape_p2p::PlaylistId, u64>,
}

/// Streaming services and the fallback between them.
pub(in crate::shell) struct ProviderState {
    pub(in crate::shell) soundcloud: Arc<SoundCloud>,
    pub(in crate::shell) ytmusic: Arc<YtMusic>,
    pub(in crate::shell) spotify: Arc<Spotify>,
    pub(in crate::shell) spotify_state: SpotifyState,
    /// `yt-dlp` found in PATH (fallback for YouTube streams).
    pub(in crate::shell) yt_dlp: bool,
    /// Offer to install `yt-dlp` when a track needs it.
    pub(in crate::shell) ytdlp_install: ytdlp::YtDlpInstall,
    /// Fallback: track from another service (`provider:id`) → YouTube Music equivalent.
    pub(in crate::shell) matches: HashMap<String, TrackRef>,
    /// Uncertain match to confirm.
    pub(in crate::shell) pending_match: Option<PendingMatch>,
    /// Service tracks seen in search, by ID.
    pub(in crate::shell) catalog: HashMap<String, RemoteTrack>,
}

/// Dialogs and context menus drawn above the page.
pub(in crate::shell) struct LayerState {
    /// Open dialog.
    pub(in crate::shell) modal: Option<Modal>,
    pub(in crate::shell) overlay: overlay::OverlayMotion,
    /// Open context menu.
    pub(in crate::shell) menu: Option<MenuState>,
    /// Service track targeted by the `MenuTarget::Remote` menu (catalog key).
    pub(in crate::shell) menu_remote: Option<String>,
    /// Keyboard focus for overlays (menus, dialogs without a field).
    pub(in crate::shell) overlay_focus: FocusHandle,
}

/// Desktop integrations: media keys, Last.fm, Discord.
pub(in crate::shell) struct SystemState {
    /// Outcome of the last check for updates asked from Settings › About.
    pub(in crate::shell) about_check: integrations::about::AboutCheck,
    /// Media keys, notification-area icon and global shortcuts.
    pub(in crate::shell) os: integrations::os_controls::OsControls,
    /// Last.fm account form, scrobbling thread, and whether an account is connected.
    pub(in crate::shell) lastfm_form: integrations::system::LastfmForm,
    pub(in crate::shell) scrobbler: Option<crate::lastfm::Scrobbler>,
    pub(in crate::shell) lastfm_connected: bool,
    /// Discord Rich Presence: connection thread, and whether a track has played since launch.
    pub(in crate::shell) presence: crate::discord::Presence,
    pub(in crate::shell) presence_armed: bool,
}
