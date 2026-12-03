//! App structure: title bar, sidebar, central area, player bar, and their variants by window width.

mod chrome;
mod collection;
mod integrations;
mod overlays;
mod p2p;
mod pages;
mod player;
mod screens;
mod widgets;

use chrome::{mini, player_bar};
use integrations::{credentials, import_page, spotify, ytdlp, ytmusic};
use overlays::{dragdrop, manage, notices, overlay, polish};
use p2p::{sharing, social};
use player::{playback, visuals};
use screens::{home, library_page, search, settings_page};

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mixtape_audio::{Player, Status};
use mixtape_core::{Queue, TrackRef};
use mixtape_provider_soundcloud::SoundCloud;
use mixtape_provider_spotify::Spotify;
use mixtape_provider_ytmusic::YtMusic;
use mixtape_ui::chrome::TitleBar;
use mixtape_ui::components::{Ambient, Peer};
use mixtape_ui::gpui::*;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::artwork::ArtworkCache;
use crate::demo::{self, DemoTrack};
use crate::fullscreen::{self, FullTab, FullView, LyricsView, PlayerEvent};
use crate::library::LocalTrack;
use crate::settings::BackgroundChoice;
use crate::settings::Settings;
use collection::{HistoryEvent, LibPlaylist, PlaylistRow};

pub use search::RemoteTrack;
pub use sharing::is_invite_link;

/// Display name of a service ("YouTube Music", "Local file", …).
pub fn provider_label(p: mixtape_core::ProviderId) -> String {
    player_bar::provider_name(p)
}
use library_page::{LibraryFilter, LibraryTab};
use overlay::{Inputs, MenuState, Modal};
use search::SearchState;
use settings_page::{SettingsForm, SettingsTab};
use spotify::SpotifyState;
use ytmusic::{BrowseState, PendingMatch, QueueContext};

/// Screen shown in the central area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    Library,
    Queue,
    Friends,
    Settings,
    Import,
    /// YouTube Music artist page (content in `AppShell::browse`).
    Artist,
    /// YouTube Music album or playlist page.
    Album,
    /// Spotify playlist (content in `AppShell::spotify_state`).
    SpotifyPlaylist,
    /// P2P shared playlist (content in `AppShell::sharing`).
    Shared(mixtape_p2p::PlaylistId),
    /// Refused or pending updates of a shared playlist.
    SharedConflicts(mixtape_p2p::PlaylistId),
    /// Activity feed of a shared playlist.
    SharedActivity(mixtape_p2p::PlaylistId),
    /// Synchronized listening in progress (or received invitations).
    Listen,
    /// A friend's profile (member of a shared playlist).
    Friend(mixtape_p2p::PublicKey),
    PlaylistEdit(mixtape_p2p::PlaylistId),
}

/// Layout, chosen from the window width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// ≥ 1100 px: full sidebar (240 px).
    Wide,
    /// 720 to 1100 px: collapsed sidebar (72 px), as in the "Tablet" mockup.
    Medium,
    /// < 720 px: bottom navigation and mini player (the "420 px" mockup).
    Narrow,
}

impl Layout {
    pub fn for_width(width: Pixels) -> Self {
        let w = f32::from(width);
        if w >= 1100.0 {
            Self::Wide
        } else if w >= 720.0 {
            Self::Medium
        } else {
            Self::Narrow
        }
    }
}

pub struct AppShell {
    screen: Screen,
    /// Changes on each page change: replays the entrance animation.
    nav_gen: u64,
    /// Files added by the user; the queue refers to them by index.
    library: Vec<LocalTrack>,
    queue: Queue,
    player: Option<mixtape_audio::Player>,
    /// Why the audio output could not be opened.
    audio_error: Option<String>,
    /// Last playback error, shown as a banner.
    playback_error: Option<String>,
    /// Settings that could not be saved.
    settings_error: Option<String>,
    status: Option<Status>,
    /// When `status` was read.
    status_at: std::time::Instant,
    /// Smoothed playback clock: word-by-word lyrics interpolate the position.
    clock: player::clock::PlayClock,
    /// Position shown at the last draw (see `needs_redraw`).
    drawn_position: Duration,
    /// ID of the last load sent to the engine.
    current_load: u64,
    /// Outcome of the last check for updates asked from Settings › About.
    about_check: integrations::about::AboutCheck,
    /// Media keys, notification-area icon and global shortcuts.
    os: integrations::os_controls::OsControls,
    /// Last.fm account form, scrobbling thread, and whether an account is connected.
    lastfm_form: integrations::system::LastfmForm,
    scrobbler: Option<crate::lastfm::Scrobbler>,
    lastfm_connected: bool,
    /// Autoplay: a search is running, and the track it was started for.
    radio_busy: bool,
    radio_seed: Option<TrackRef>,
    /// What was listened to: history and statistics.
    history_period: mixtape_userdata::history::Period,
    listen_history: mixtape_userdata::history::History,
    /// The listen being counted (history, scrobbles).
    listening: Option<player::listening::ListenTracker>,
    /// Short messages (four seconds), top right.
    notices: Vec<notices::Notice>,
    /// Next track opened ahead in the engine (gapless / crossfade).
    preload: Option<player::preload::Preload>,
    /// Incremented for each preload request: a stale answer is dropped.
    preload_generation: u64,
    volume: f32,
    /// Tracks liked in Mixtape (the player's heart button).
    likes: crate::likes::Likes,
    /// Catalog entries created for liked tracks (once, at startup).
    likes_cataloged: bool,
    /// Resume state read at launch, applied on the first tick.
    restore: Option<crate::resume::Resume>,
    /// Position to restart from once the resumed track is loaded.
    resume_at: Option<(mixtape_core::TrackRef, u64)>,
    /// Last resume state written to disk, and ticks since.
    resume_saved: Option<crate::resume::Resume>,
    resume_ticks: u32,
    /// Files being analyzed (tags, duration).
    analyzing: usize,
    demo_tracks: Vec<DemoTrack>,
    /// User playlists (all held by the sharing node).
    playlists: Vec<LibPlaylist>,
    settings: Settings,
    /// Discord Rich Presence: connection thread, and whether a track has played since launch.
    presence: crate::discord::Presence,
    presence_armed: bool,
    soundcloud: Arc<SoundCloud>,
    ytmusic: Arc<YtMusic>,
    spotify: Arc<Spotify>,
    spotify_state: SpotifyState,
    /// `yt-dlp` found in PATH (fallback for YouTube streams).
    yt_dlp: bool,
    /// Offer to install `yt-dlp` when a track needs it.
    ytdlp_install: ytdlp::YtDlpInstall,
    /// Fallback: track from another service (`provider:id`) → YouTube Music equivalent.
    matches: HashMap<String, TrackRef>,
    /// Uncertain match to confirm.
    pending_match: Option<PendingMatch>,
    /// Where the rest of the queue comes from (album, artist, liked tracks).
    queue_context: Option<QueueContext>,
    browse: BrowseState,
    /// Service tracks seen in search, by ID.
    catalog: HashMap<String, RemoteTrack>,
    artwork: ArtworkCache,
    search: SearchState,
    settings_tab: SettingsTab,
    /// Preset list of the equalizer is open.
    eq_menu_open: bool,
    settings_form: SettingsForm,
    /// P2P sharing: iroh node, shared playlists, diagnostics.
    sharing: sharing::Sharing,
    /// Synchronized listening, friends, activity and notifications.
    social: social::Social,
    /// Automatic dismissal of result banners (social, sharing).
    banner_fade: [Fade; 2],
    /// Spotify to YouTube Music import.
    import: import_page::ImportState,
    /// Home, What's new, update, shortcuts.
    polish: polish::Polish,
    /// Mini player window, if open.
    mini: Option<WindowHandle<mini::MiniPlayer>>,
    /// Draft of the new-playlist dialog.
    draft: manage::Draft,
    /// Draft of the edit page.
    edit: manage::EditDraft,
    /// Drag in progress (file over the window, tracks being dragged).
    drag: dragdrop::DragState,
    /// Received invitation to show on the next render.
    pending_offer: Option<mixtape_p2p::PlaylistId>,
    /// Sidebar collapsed with Ctrl B (even in a wide window).
    sidebar_collapsed: bool,
    /// Checks done on first render (What's new, pending installer).
    started: bool,
    ticks: u64,
    /// Stream resolution in progress (service track): request number.
    resolving: Option<u64>,
    resolve_generation: u64,
    /// Usable width of the central area (without margins), for grids.
    main_width: f32,
    /// Open dialog.
    modal: Option<Modal>,
    overlay: overlay::OverlayMotion,
    /// Open context menu.
    menu: Option<MenuState>,
    /// Service track targeted by the `MenuTarget::Remote` menu (catalog key).
    menu_remote: Option<String>,
    /// Keyboard focus for overlays (menus, dialogs without a field).
    overlay_focus: FocusHandle,
    inputs: Inputs,
    /// Full-screen player open, on this tab.
    full_player: Option<FullTab>,
    library_tab: LibraryTab,
    library_filter: LibraryFilter,
    library_list: bool,
    library_sort: usize,
    playlist_rows: Vec<PlaylistRow>,
    /// Seed for the banner cover draw: changes on each playlist open, stays fixed while viewing it.
    banner_seed: u64,
    selected_rows: BTreeSet<usize>,
    history: Vec<HistoryEvent>,
    /// History: hidden entries and per-playlist clearing.
    history_hidden: std::collections::HashSet<String>,
    history_cleared: HashMap<mixtape_p2p::PlaylistId, u64>,
    /// Playlists pinned to the top of the library.
    pinned: BTreeSet<usize>,
    /// Chosen audio output (demo: the engine does not enumerate devices).
    /// System audio outputs, re-read when the dialog opens.
    outputs: Vec<mixtape_audio::OutputDevice>,
    lang_open: bool,
    /// Language follows the system's.
    lang_system: bool,
    /// Background (cover, image, video) and accent colour taken from the cover.
    visuals: visuals::Visuals,
    /// Lyrics per track (title and artist).
    lyrics: HashMap<String, visuals::LyricState>,
    _subscriptions: Vec<Subscription>,
    _ticker: Task<()>,
}

const TICK: Duration = Duration::from_millis(200);

impl AppShell {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            let appearance = mixtape_ui::theme::appearance_of(window.appearance());
            mixtape_ui::theme::set_appearance(appearance, cx);
        });
        let mut subscriptions = vec![appearance];
        subscriptions.extend(mixtape_ui::observe_design(cx));
        // On quit: write the resume state now (exact position).
        subscriptions.push(cx.on_app_quit(|shell, _| {
            shell.save_resume(true);
            // Clear the Discord activity now (otherwise Discord clears it on disconnect).
            shell.presence.shutdown(Duration::from_millis(500));
            async {}
        }));

        // Poll the engine state at a fixed interval (position, end of track).
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |shell, cx| shell.tick(cx)).is_err() {
                    break;
                }
            }
        });

        let settings = Settings::load();
        let soundcloud = Arc::new(SoundCloud::new(credentials::soundcloud_credentials(&settings)));
        let ytmusic = Arc::new(YtMusic::new(credentials::load_ytmusic_cookies()));
        let spotify = spotify::provider(&settings);
        let spotify_state = SpotifyState::new(&settings, window, cx);
        // Saved Spotify account: checked in the background (subscription, session).
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |shell, cx| shell.check_spotify(cx));
        })
        .detach();
        // `yt-dlp --version` takes a moment: checked in the background.
        let check = cx
            .background_executor()
            .spawn(async { mixtape_provider_ytmusic::yt_dlp_available() });
        cx.spawn(async move |this, cx| {
            let found = check.await;
            let _ = this.update(cx, |shell, cx| {
                shell.yt_dlp = found;
                cx.notify();
            });
        })
        .detach();
        let search = SearchState::new(window, cx);
        let settings_form = SettingsForm::new(&settings, window, cx);
        let lastfm_form = integrations::system::LastfmForm::new(&settings, window, cx);
        let sharing = sharing::Sharing::new(&settings.network, window, cx);
        let import = import_page::ImportState::new(window, cx);
        let draft = manage::Draft::new(window, cx);
        let edit = manage::EditDraft::new(window, cx);
        // The sharing node starts in the background (OS keychain, network).
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |shell, cx| shell.start_sharing(cx));
        })
        .detach();
        let inputs = Inputs::new(window, cx);

        let restore = crate::resume::load();
        // Own avatar shown at launch, before the sharing node is up.
        let _ = crate::avatars::load_mine();
        let volume = restore.volume;
        // The audio output opens in the background: WASAPI runs a Windows message loop that
        // replayed a window draw while it was opening, while GPUI already held the app
        // ("RefCell already borrowed").
        let output = settings.audio.output.clone();
        let audio = cx.background_executor().spawn(async move { Player::open(output.as_deref()) });
        cx.spawn(async move |this, cx| {
            let result = audio.await;
            let _ = this.update(cx, |shell, cx| shell.audio_opened(result, cx));
        })
        .detach();

        Self {
            screen: Screen::Home,
            nav_gen: 0,
            library: Vec::new(),
            queue: Queue::new(),
            player: None,
            audio_error: None,
            playback_error: None,
            settings_error: None,
            status: None,
            status_at: std::time::Instant::now(),
            clock: player::clock::PlayClock::new(std::time::Instant::now()),
            drawn_position: Duration::ZERO,
            current_load: 0,
            about_check: integrations::about::AboutCheck::default(),
            os: integrations::os_controls::OsControls::default(),
            lastfm_form,
            scrobbler: None,
            lastfm_connected: false,
            radio_busy: false,
            radio_seed: None,
            history_period: mixtape_userdata::history::Period::default(),
            listen_history: mixtape_userdata::history::History::load(),
            listening: None,
            notices: Vec::new(),
            preload: None,
            preload_generation: 0,
            volume,
            likes: crate::likes::Likes::load(),
            likes_cataloged: false,
            restore: Some(restore),
            resume_at: None,
            resume_saved: None,
            resume_ticks: 0,
            analyzing: 0,
            demo_tracks: demo::tracks(),
            playlists: Vec::new(),
            settings,
            presence: crate::discord::Presence::start(),
            presence_armed: false,
            soundcloud,
            ytmusic,
            spotify,
            spotify_state,
            yt_dlp: false,
            ytdlp_install: ytdlp::YtDlpInstall::default(),
            matches: HashMap::new(),
            pending_match: None,
            queue_context: None,
            browse: BrowseState::default(),
            catalog: HashMap::new(),
            artwork: ArtworkCache::new(),
            banner_fade: Default::default(),
            search,
            settings_tab: SettingsTab::Appearance,
            eq_menu_open: false,
            settings_form,
            sharing,
            social: social::Social::default(),
            import,
            polish: polish::Polish::default(),
            mini: None,
            draft,
            edit,
            pending_offer: None,
            drag: dragdrop::DragState::default(),
            sidebar_collapsed: false,
            started: false,
            ticks: 0,
            resolving: None,
            resolve_generation: 0,
            main_width: 1136.0,
            modal: None,
            overlay: overlay::OverlayMotion::default(),
            menu: None,
            menu_remote: None,
            overlay_focus: cx.focus_handle(),
            inputs,
            full_player: None,
            library_tab: LibraryTab::default(),
            library_filter: LibraryFilter::default(),
            library_list: false,
            library_sort: 0,
            playlist_rows: Vec::new(),
            banner_seed: mixtape_core::now_ms(),
            selected_rows: BTreeSet::new(),
            history: Vec::new(),
            history_hidden: Default::default(),
            history_cleared: HashMap::new(),
            pinned: BTreeSet::new(),
            outputs: Vec::new(),
            lang_open: false,
            lang_system: true,
            visuals: visuals::Visuals::default(),
            lyrics: HashMap::new(),
            _subscriptions: subscriptions,
            _ticker: ticker,
        }
    }

    fn navigate(
        &mut self,
        screen: Screen,
        cx: &mut Context<Self>,
    ) {
        if self.screen != screen {
            self.polish.history.push(self.screen);
            if self.polish.history.len() > 50 {
                self.polish.history.remove(0);
            }
        }
        self.navigate_no_history(screen, cx);
    }

    /// Navigate without recording the screen left (back navigation).
    fn navigate_no_history(
        &mut self,
        screen: Screen,
        cx: &mut Context<Self>,
    ) {
        if self.screen != screen {
            self.nav_gen = self.nav_gen.wrapping_add(1);
            self.selected_rows.clear();
            self.banner_seed = mixtape_core::now_ms();
            // Visit ended: "since your last visit" now starts from here.
            if let Screen::Shared(id) = self.screen {
                self.mark_seen(id);
            }
        }
        self.screen = screen;
        self.full_player = None;
        self.rebuild_rows();
        if screen == Screen::Library {
            self.load_spotify_library(false, cx);
            self.load_library(false, cx);
        }
        cx.notify();
    }

    /// Friends online (members of a shared playlist, connected).
    fn online_friends(&self) -> Vec<Peer> {
        self.social
            .friends
            .iter()
            .filter(|f| f.online())
            .map(|f| {
                let name = widgets::person(f.pseudo.as_deref(), &f.user);
                widgets::peer_for(&name, &f.user, Some(true))
            })
            .collect()
    }

    fn open_lib_playlist(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.playlists.get(index).map(|p| p.id) {
            self.navigate(Screen::Shared(id), cx);
        }
    }
}

impl AppShell {
    /// What the full-screen player shows: the current track, otherwise the demo track at 1:42
    /// with its sample lyrics.
    fn full_view(
        &self,
        window_height: f32,
    ) -> FullView {
        let session = self.online_friends();
        let cover_size = fullscreen::cover_size_for(window_height);
        // "Visualizer" background: the same visual as the app, live.
        let backdrop = if self.visualizer_active() {
            self.visuals.current.clone().map(|current| fullscreen::Backdrop {
                current,
                previous: None,
                generation: 0,
                live: true,
            })
        } else {
            self.visuals.full.clone().map(|current| fullscreen::Backdrop {
                current,
                previous: self.visuals.full_previous.clone(),
                generation: self.visuals.full_generation,
                live: false,
            })
        };
        let upcoming = self
            .queue
            .upcoming()
            .filter_map(|i| {
                let d = self.display(&self.queue.tracks()[i])?;
                Some((i, d.title, d.artist, d.duration_ms))
            })
            .collect();
        match self.now_playing() {
            Some(n) => {
                let key = visuals::lyrics_key(&n.title, &n.artist);
                let position_ms = self.smooth_position(&n);
                FullView {
                    title: n.title,
                    artist: n.artist,
                    album: n.album,
                    provider: n.provider,
                    fallback_from: n.fallback_from,
                    monogram: n.monogram,
                    color: n.color,
                    image: self.current_artwork_hd().or(n.image),
                    position_ms,
                    duration_ms: n.duration_ms,
                    playing: n.playing,
                    volume: self.volume,
                    liked: self.is_liked(),
                    shuffle: self.queue.shuffle(),
                    repeat: self.queue.repeat() != mixtape_core::RepeatMode::Off,
                    lyrics: match self.lyrics.get(&key) {
                        None | Some(visuals::LyricState::Loading) => LyricsView::Loading,
                        Some(visuals::LyricState::Ready(l)) => LyricsView::Ready(l.clone()),
                        Some(visuals::LyricState::Missing) => LyricsView::Missing,
                        Some(visuals::LyricState::Failed(e, _)) => LyricsView::Failed(e.clone()),
                    },
                    upcoming,
                    session,
                    still: self.settings.appearance.reduce_motion,
                    backdrop: backdrop.clone(),
                    cover_size,
                    top_inset: mixtape_ui::chrome::Platform::current().titlebar_height().into(),
                }
            }
            None => FullView {
                title: mixtape_ui::i18n::t!("player-nothing"),
                artist: String::new(),
                album: None,
                provider: mixtape_core::ProviderId::YtMusic,
                fallback_from: None,
                monogram: "♪".into(),
                color: mixtape_theme::Color::rgb(0xF0, 0xA2, 0x3B),
                image: None,
                position_ms: 0,
                duration_ms: 0,
                playing: false,
                volume: self.volume,
                liked: false,
                shuffle: self.queue.shuffle(),
                repeat: false,
                lyrics: LyricsView::Missing,
                upcoming,
                session,
                still: self.settings.appearance.reduce_motion,
                backdrop: backdrop.clone(),
                cover_size,
                top_inset: mixtape_ui::chrome::Platform::current().titlebar_height().into(),
            },
        }
    }

    /// Playback position at draw time, given by the smoothed clock (the engine is read only
    /// five times a second, too rarely to sweep a word).
    /// No extrapolation while paused or loading.
    fn smooth_position(
        &self,
        n: &playback::NowPlaying,
    ) -> u64 {
        let playing = self.resolving.is_none()
            && matches!(
                self.status.as_ref().map(|s| &s.state),
                Some(mixtape_audio::PlaybackState::Playing)
            );
        if !playing {
            return n.position_ms;
        }
        let position = self.clock.position_ms(std::time::Instant::now());
        if n.duration_ms > 0 { position.min(n.duration_ms) } else { position }
    }

    fn full_event(
        &mut self,
        ev: PlayerEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            PlayerEvent::Close => self.full_player = None,
            PlayerEvent::Tab(tab) => self.full_player = Some(tab),
            PlayerEvent::Seek(v) => self.seek_ratio(v, cx),
            PlayerEvent::Toggle => self.toggle_play(cx),
            PlayerEvent::Previous => self.previous(cx),
            PlayerEvent::Next => self.next(cx),
            PlayerEvent::Shuffle => self.toggle_shuffle(cx),
            PlayerEvent::Repeat => self.cycle_repeat(cx),
            PlayerEvent::Like => self.toggle_like(cx),
            PlayerEvent::PlayQueue(i) => self.play_queue_index(i, cx),
            PlayerEvent::SeekMs(ms) => self.seek_to(Duration::from_millis(ms), cx),
            PlayerEvent::Volume(v) => self.set_volume(v, cx),
        }
        cx.notify();
    }

    pub(super) fn open_full_player(
        &mut self,
        tab: FullTab,
        cx: &mut Context<Self>,
    ) {
        self.full_player = Some(tab);
        self.menu = None;
        self.sync_visuals(cx);
        cx.notify();
    }

    /// Title bar: over an image background (or the full-screen player), the same veil as the
    /// sidebar and player bar.
    fn title_bar(
        &self,
        full_player: bool,
        cx: &App,
    ) -> TitleBar {
        let c = &cx.theme().colors;
        let over_image =
            if full_player { self.visuals.full.is_some() } else { self.visuals.current.is_some() };
        if !over_image {
            return TitleBar::new();
        }
        TitleBar::new()
            .background(c.surface.mix(mixtape_theme::Color::BLACK, 0.3).alpha(0.22))
            .border(c.text_primary.alpha(0.03))
    }

    /// Global shortcuts: Ctrl+K (palette), Escape (closes the top layer).
    fn on_root_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &ev.keystroke;
        if (k.modifiers.control || k.modifiers.platform) && k.key == "k" {
            self.open_modal(Modal::Palette { selected: 0 }, window, cx);
            cx.stop_propagation();
        } else if (!k.modifiers.control
            && !k.modifiers.platform
            && !k.modifiers.alt
            && matches!(k.key.as_str(), "1" | "2" | "3" | "enter" | "s")
            && self.import_key(&k.key, cx))
            || (k.key != "escape" && self.shortcut(ev, window, cx))
        {
            // Import review first, then global shortcuts.
            cx.stop_propagation();
        } else if k.key == "escape" {
            if self.modal.is_some() || self.menu.is_some() {
                self.close_overlays(window, cx);
            } else if self.full_player.is_some() {
                self.full_player = None;
                cx.notify();
            } else if !self.selected_rows.is_empty() {
                self.selected_rows.clear();
                cx.notify();
            }
        }
    }

    /// Ambient glow: the gradient, or the fallback while the chosen image is not (yet) ready.
    /// Tinted by the current track for the "cover" background.
    fn ambient(
        &self,
        layout: Layout,
        cx: &App,
    ) -> Option<Ambient> {
        let a = &self.settings.appearance;
        let choice = self.background_choice(cx);
        let tint = match choice {
            BackgroundChoice::Plain => return None,
            BackgroundChoice::Artwork => self.now_playing().map(|n| n.color),
            _ => None,
        };
        Some(
            Ambient::new()
                .force(true)
                .tint(tint)
                .still(a.reduce_motion)
                .dim(a.dim)
                .strength(if layout == Layout::Narrow { 0.75 } else { 1.0 }),
        )
    }
}

impl Render for AppShell {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let viewport = f32::from(window.viewport_size().width);
        let layout = match Layout::for_width(window.viewport_size().width) {
            Layout::Wide if self.sidebar_collapsed => Layout::Medium,
            l => l,
        };
        if !self.started {
            self.started = true;
            // Installer downloaded "for the next launch".
            if let Some(path) = self.settings.app.pending_installer.take() {
                self.persist_settings();
                if std::path::Path::new(&path).exists()
                    && crate::update::install(std::path::Path::new(&path)).is_ok()
                {
                    cx.quit();
                }
            }
            self.maybe_whats_new(window, cx);
            self.check_update(cx);
            self.start_lastfm();
            self.os.attach(window, window.window_handle());
        }
        if self.modal.is_none()
            && let Some(playlist) = self.pending_offer.take()
        {
            self.open_modal(overlay::Modal::Offer { playlist }, window, cx);
        }
        self.track_overlays(cx);
        if std::mem::take(&mut self.social.merge_check) {
            self.check_merges(window, cx);
        }
        // Central area: window − sidebar − 2 × 32 of margins.
        let sidebar = match layout {
            Layout::Wide => 240.0,
            Layout::Medium => 72.0,
            Layout::Narrow => 0.0,
        };
        let margins = if layout == Layout::Narrow { 36.0 } else { 64.0 };
        self.main_width = (viewport - sidebar - margins).max(200.0);
        let accent = theme.colors.accent.hsla();

        let root = mixtape_ui::keyboard_navigation(div())
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.colors.surface.hsla())
            .text_color(theme.colors.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .text_size(px(theme.typography.size_md))
            // Files or folders dropped on the window: added to the queue.
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_2().border_color(accent))
            .on_drag_move(cx.listener(|this, _: &DragMoveEvent<ExternalPaths>, _, cx| {
                this.drag.file_over = Some(std::time::Instant::now());
                cx.notify();
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.drag.file_over = None;
                this.add_paths(paths.paths().to_vec(), cx);
            }))
            .track_focus(&self.overlay_focus)
            .on_key_down(cx.listener(Self::on_root_key));
        let root = match self.backdrop_layer(window, cx) {
            Some(layer) => root.child(layer),
            None => root.children(self.ambient(layout, cx)),
        };

        if let Some(tab) = self.full_player {
            let view = self.full_view(f32::from(window.viewport_size().height));
            // Word-by-word lyrics: one draw per frame, so the fill is smooth.
            if tab == FullTab::Lyrics && view.playing && !view.still && view.lyrics.is_word_synced()
            {
                window.request_animation_frame();
            }
            let this = cx.entity().downgrade();
            let emit: fullscreen::PlayerEmit = Rc::new(move |ev, window, cx| {
                let _ = this.update(cx, |shell, cx| shell.full_event(ev, window, cx));
            });
            let modal = self.modal_layer(window, cx);
            // The title bar sits over the player: the blurred background shows under it.
            return root
                .child(
                    div().flex_1().min_h_0().child(fullscreen::full_player(&view, tab, &emit, cx)),
                )
                .child(div().absolute().top_0().left_0().w_full().child(self.title_bar(true, cx)))
                .children(modal);
        }
        if !self.settings.app.onboarded {
            let modal = self.modal_layer(window, cx);
            return root
                .child(self.title_bar(false, cx))
                .child(div().flex_1().min_h_0().child(self.onboarding(cx)))
                .children(modal);
        }
        let modal = self.modal_layer(window, cx);
        let menu = self.menu_layer(window, cx);
        let toasts = self.toast_layer(cx);
        let notices = self.notice_layer(window);

        match layout {
            Layout::Narrow => root
                .child(self.title_bar(false, cx))
                .child(self.narrow(cx))
                .children(modal)
                .children(menu)
                .children(self.toast_layer(cx))
                .children(notices),
            Layout::Wide | Layout::Medium => root
                .child(self.title_bar(false, cx))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .min_h_0()
                        .child(self.sidebar(layout == Layout::Medium, cx))
                        .child(
                            div()
                                .id("main")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .px(px(32.0))
                                .pt(px(20.0))
                                .pb(px(32.0))
                                .flex()
                                .flex_col()
                                .gap(px(16.0))
                                .children(self.banners(cx))
                                .child(self.page(cx)),
                        ),
                )
                .child(self.player_bar(layout, cx))
                .children(modal)
                .children(menu)
                .children(toasts)
                .children(notices)
                .children(self.drop_overlay(cx)),
        }
    }
}

/// Result banner that clears itself: 4 s for success, 8 s for an error (time to read it).
#[derive(Debug, Default)]
struct Fade {
    shown: Option<(bool, String)>,
    since: Option<std::time::Instant>,
}

impl Fade {
    const OK: Duration = Duration::from_secs(4);
    const ERROR: Duration = Duration::from_secs(8);

    /// Clears `message` once its delay has passed. A new message restarts the delay.
    /// Returns `true` when it has just been cleared (needs a redraw).
    fn expire(
        &mut self,
        message: &mut Option<(bool, String)>,
    ) -> bool {
        if *message != self.shown {
            self.shown = message.clone();
            self.since = Some(std::time::Instant::now());
            return false;
        }
        let Some((ok, _)) = message else {
            return false;
        };
        let ttl = if *ok { Self::OK } else { Self::ERROR };
        if self.since.is_some_and(|t| t.elapsed() >= ttl) {
            *message = None;
            self.shown = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod fade_tests {
    use super::Fade;

    #[test]
    fn banner_disappears_after_its_delay() {
        let mut fade = Fade::default();
        let mut msg = Some((true, "Added".to_owned()));
        assert!(!fade.expire(&mut msg), "new message: the delay starts");
        assert!(!fade.expire(&mut msg), "too early");
        fade.since = Some(std::time::Instant::now() - Fade::OK);
        assert!(fade.expire(&mut msg));
        assert_eq!(msg, None);
        // An error stays longer.
        let mut err = Some((false, "Failed".to_owned()));
        fade.expire(&mut err);
        fade.since = Some(std::time::Instant::now() - Fade::OK);
        assert!(!fade.expire(&mut err));
        fade.since = Some(std::time::Instant::now() - Fade::ERROR);
        assert!(fade.expire(&mut err));
    }
}
