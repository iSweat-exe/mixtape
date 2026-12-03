//! Structure de l'application : barre de titre, barre latérale, zone centrale,
//! barre de lecture, et leurs variantes selon la largeur de la fenêtre.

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
use overlays::{dragdrop, manage, overlay, polish};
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
use mixtape_ui::chrome::TitleBar;
use mixtape_ui::components::{Ambient, Peer};
use mixtape_ui::gpui::*;
use mixtape_ui::{ActiveTheme, ToHsla};
use mixtape_provider_ytmusic::YtMusic;

use crate::artwork::ArtworkCache;
use crate::demo::{self, DemoTrack};
use crate::fullscreen::{self, FullTab, FullView, LyricsView, PlayerEvent};
use crate::library::LocalTrack;
use crate::settings::BackgroundChoice;
use crate::settings::Settings;
use collection::{HistoryEvent, LibPlaylist, PlaylistRow};

pub use search::RemoteTrack;
pub use sharing::is_invite_link;

/// Nom affiché d'un service (« YouTube Music », « Fichier local »…).
pub fn provider_label(p: mixtape_core::ProviderId) -> String {
    player_bar::provider_name(p)
}
use library_page::{LibraryFilter, LibraryTab};
use overlay::{Inputs, MenuState, Modal};
use search::SearchState;
use settings_page::{SettingsForm, SettingsTab};
use spotify::SpotifyState;
use ytmusic::{BrowseState, PendingMatch, QueueContext};

/// Écran affiché dans la zone centrale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    Library,
    Queue,
    Friends,
    Settings,
    Import,
    /// Page d'artiste YouTube Music (contenu dans `AppShell::browse`).
    Artist,
    /// Page d'album ou de playlist YouTube Music.
    Album,
    /// Playlist Spotify (contenu dans `AppShell::spotify_state`).
    SpotifyPlaylist,
    /// Playlist partagée en P2P (contenu dans `AppShell::sharing`).
    Shared(mixtape_p2p::PlaylistId),
    /// Mises à jour refusées ou en attente d'une playlist partagée.
    SharedConflicts(mixtape_p2p::PlaylistId),
    /// Fil d'activité d'une playlist partagée.
    SharedActivity(mixtape_p2p::PlaylistId),
    /// Écoute synchronisée en cours (ou invitations reçues).
    Listen,
    /// Fiche d'un ami (membre d'une playlist partagée).
    Friend(mixtape_p2p::PublicKey),
    /// Page d'édition d'une playlist.
    PlaylistEdit(mixtape_p2p::PlaylistId),
}

/// Disposition, choisie d'après la largeur de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// ≥ 1100 px : barre latérale complète (240 px).
    Wide,
    /// 720 à 1100 px : barre latérale repliée (72 px), comme la maquette « Tablette ».
    Medium,
    /// < 720 px : navigation en bas et mini-lecteur (maquette « 420 px »).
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
    /// Change à chaque changement de page : rejoue l'entrée animée.
    nav_gen: u64,
    /// Fichiers ajoutés par l'utilisateur ; la file y renvoie par index.
    library: Vec<LocalTrack>,
    queue: Queue,
    player: Option<mixtape_audio::Player>,
    /// Pourquoi la sortie audio n'a pas pu s'ouvrir.
    audio_error: Option<String>,
    /// Dernière erreur de lecture, affichée en bandeau.
    playback_error: Option<String>,
    /// Réglages qui n'ont pas pu être enregistrés.
    settings_error: Option<String>,
    status: Option<Status>,
    /// Quand `status` a été lu.
    status_at: std::time::Instant,
    /// Horloge lissée de la lecture : les paroles mot par mot interpolent la position.
    clock: player::clock::PlayClock,
    /// Position affichée au dernier dessin (voir `needs_redraw`).
    drawn_position: Duration,
    /// Identifiant du dernier chargement envoyé au moteur.
    current_load: u64,
    volume: f32,
    /// Titres aimés depuis Mixtape (cœur du lecteur).
    likes: crate::likes::Likes,
    /// Fiches de catalogue créées pour les titres aimés (une fois au démarrage).
    likes_cataloged: bool,
    /// Reprise lue au lancement, appliquée au premier battement.
    restore: Option<crate::resume::Resume>,
    /// Position où repartir une fois la piste reprise chargée.
    resume_at: Option<(mixtape_core::TrackRef, u64)>,
    /// Dernière reprise écrite sur disque, et battements depuis.
    resume_saved: Option<crate::resume::Resume>,
    resume_ticks: u32,
    /// Fichiers en cours d'analyse (étiquettes, durée).
    analyzing: usize,
    demo_tracks: Vec<DemoTrack>,
    /// Playlists de l'utilisateur (toutes tenues par le nœud de partage).
    playlists: Vec<LibPlaylist>,
    settings: Settings,
    /// Discord Rich Presence : fil de connexion, et « une piste a été lue depuis le lancement ».
    presence: crate::discord::Presence,
    presence_armed: bool,
    soundcloud: Arc<SoundCloud>,
    ytmusic: Arc<YtMusic>,
    spotify: Arc<Spotify>,
    spotify_state: SpotifyState,
    /// `yt-dlp` trouvé dans le PATH (secours pour les flux YouTube).
    yt_dlp: bool,
    /// Proposition d'installer `yt-dlp` quand un titre en a besoin.
    ytdlp_install: ytdlp::YtDlpInstall,
    /// Repli : piste d'un autre service (`provider:id`) → équivalent YouTube Music.
    matches: HashMap<String, TrackRef>,
    /// Correspondance incertaine à faire confirmer.
    pending_match: Option<PendingMatch>,
    /// D'où vient la suite de la file (album, artiste, titres aimés).
    queue_context: Option<QueueContext>,
    browse: BrowseState,
    /// Pistes des services vues dans la recherche, par identifiant.
    catalog: HashMap<String, RemoteTrack>,
    artwork: ArtworkCache,
    search: SearchState,
    settings_tab: SettingsTab,
    settings_form: SettingsForm,
    /// Partage P2P : nœud iroh, playlists partagées, diagnostic.
    sharing: sharing::Sharing,
    /// Écoute synchronisée, amis, activité et notifications.
    social: social::Social,
    /// Effacement automatique des bandeaux de résultat (social, partage).
    banner_fade: [Fade; 2],
    /// Import Spotify vers YouTube Music.
    import: import_page::ImportState,
    /// Accueil, Nouveautés, mise à jour, raccourcis.
    polish: polish::Polish,
    /// Fenêtre du mini-lecteur, si elle est ouverte.
    mini: Option<WindowHandle<mini::MiniPlayer>>,
    /// Brouillon du dialogue de création de playlist.
    draft: manage::Draft,
    /// Brouillon de la page d'édition.
    edit: manage::EditDraft,
    /// Glissement en cours (fichier au-dessus de la fenêtre, pistes glissées).
    drag: dragdrop::DragState,
    /// Invitation reçue à montrer au prochain affichage.
    pending_offer: Option<mixtape_p2p::PlaylistId>,
    /// Barre latérale repliée par Ctrl B (même en fenêtre large).
    sidebar_collapsed: bool,
    /// Vérifications faites au premier affichage (Nouveautés, installation en attente).
    started: bool,
    ticks: u64,
    /// Résolution de flux en cours (piste d'un service) : numéro de demande.
    resolving: Option<u64>,
    resolve_generation: u64,
    /// Largeur utile de la zone centrale (sans marges), pour les grilles.
    main_width: f32,
    /// Dialogue ouvert.
    modal: Option<Modal>,
    overlay: overlay::OverlayMotion,
    /// Menu contextuel ouvert.
    menu: Option<MenuState>,
    /// Piste d'un service visée par le menu `MenuTarget::Remote` (clé du catalogue).
    menu_remote: Option<String>,
    /// Focus des couches (menus, dialogues sans champ) pour le clavier.
    overlay_focus: FocusHandle,
    inputs: Inputs,
    /// Lecteur plein écran ouvert, sur cet onglet.
    full_player: Option<FullTab>,
    library_tab: LibraryTab,
    library_filter: LibraryFilter,
    library_list: bool,
    library_sort: usize,
    /// Pistes de la playlist ouverte.
    playlist_rows: Vec<PlaylistRow>,
    /// Graine du tirage de la pochette de bannière : change à chaque ouverture
    /// d'une playlist, reste fixe pendant qu'on la regarde.
    banner_seed: u64,
    selected_rows: BTreeSet<usize>,
    /// Dernières activités de la playlist ouverte.
    history: Vec<HistoryEvent>,
    /// Historique : entrées masquées et effacement par playlist.
    history_hidden: std::collections::HashSet<String>,
    history_cleared: HashMap<mixtape_p2p::PlaylistId, u64>,
    /// Playlists épinglées en haut de la bibliothèque.
    pinned: BTreeSet<usize>,
    /// Sortie audio choisie (démo : le moteur n'énumère pas les périphériques).
    /// Sorties audio du système, relues à l'ouverture du dialogue.
    outputs: Vec<mixtape_audio::OutputDevice>,
    lang_open: bool,
    /// La langue suit celle du système.
    lang_system: bool,
    /// Fond (pochette, image, vidéo) et accent tiré de la pochette.
    visuals: visuals::Visuals,
    /// Paroles par piste (titre et artiste).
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
        // Fermeture : la reprise est écrite tout de suite (position exacte).
        subscriptions.push(cx.on_app_quit(|shell, _| {
            shell.save_resume(true);
            // Efface l'activité Discord tout de suite (sinon Discord s'en charge à la coupure).
            shell.presence.shutdown(Duration::from_millis(500));
            async {}
        }));

        // Lit l'état du moteur à intervalle régulier (position, fin de piste).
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
        // Compte Spotify enregistré : vérifié (abonnement, session) en arrière-plan.
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |shell, cx| shell.check_spotify(cx));
        })
        .detach();
        // `yt-dlp --version` prend un moment : vérifié en arrière-plan.
        let check = cx.background_executor().spawn(async { mixtape_provider_ytmusic::yt_dlp_available() });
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
        let sharing = sharing::Sharing::new(&settings.network, window, cx);
        let import = import_page::ImportState::new(window, cx);
        let draft = manage::Draft::new(window, cx);
        let edit = manage::EditDraft::new(window, cx);
        // Le nœud de partage démarre en arrière-plan (coffre de l'OS, réseau).
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |shell, cx| shell.start_sharing(cx));
        })
        .detach();
        let inputs = Inputs::new(window, cx);

        let restore = crate::resume::load();
        // Ma photo s'affiche dès le lancement, avant le nœud de partage.
        let _ = crate::avatars::load_mine();
        let volume = restore.volume;
        // La sortie audio s'ouvre en arrière-plan : WASAPI fait tourner une boucle de
        // messages Windows qui rejouait un dessin de la fenêtre pendant son ouverture,
        // alors que GPUI tenait déjà l'application (« RefCell already borrowed »).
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

    /// Navigation sans mémoriser l'écran quitté (retour arrière).
    fn navigate_no_history(
        &mut self,
        screen: Screen,
        cx: &mut Context<Self>,
    ) {
        if self.screen != screen {
            self.nav_gen = self.nav_gen.wrapping_add(1);
            self.selected_rows.clear();
            self.banner_seed = mixtape_core::now_ms();
            // Visite terminée : « depuis votre dernière visite » part de maintenant.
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

    /// Amis en ligne (membres d'une playlist partagée, connectés).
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

    /// Ouvre la playlist numéro `index` de `playlists`.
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
    /// Ce qu'affiche le lecteur plein écran : la piste en cours, sinon la piste
    /// de démonstration à 1:42 avec ses paroles d'exemple.
    fn full_view(
        &self,
        window_height: f32,
    ) -> FullView {
        let session = self.online_friends();
        let cover_size = fullscreen::cover_size_for(window_height);
        // Fond « visualiseur » : le même visuel que l'application, en direct.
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

    /// Position de lecture à l'instant du dessin, donnée par l'horloge lissée (le
    /// moteur n'est lu que cinq fois par seconde, trop peu pour balayer un mot).
    /// Pas d'extrapolation pendant une pause ou un chargement.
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

    /// Barre de titre : sur un fond d'image (ou le lecteur plein écran), le même
    /// voile que la barre latérale et la barre de lecture.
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

    /// Raccourcis globaux : Ctrl+K (palette), Échap (ferme la couche du dessus).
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
            // Révision de l'import d'abord, puis raccourcis globaux.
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

    /// Halo ambiant : le dégradé, ou le repli quand l'image choisie n'est pas
    /// (encore) prête. Teinté par la piste en cours pour le fond « pochette ».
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
            // Installateur téléchargé « pour le prochain lancement ».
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
        // Zone centrale : fenêtre − barre latérale − 2 × 32 de marges.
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
            // Fichiers ou dossiers déposés sur la fenêtre : ajoutés à la file.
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
            // Paroles mot par mot : un dessin par image, pour que le remplissage soit fluide.
            if tab == FullTab::Lyrics && view.playing && !view.still && view.lyrics.is_word_synced()
            {
                window.request_animation_frame();
            }
            let this = cx.entity().downgrade();
            let emit: fullscreen::PlayerEmit = Rc::new(move |ev, window, cx| {
                let _ = this.update(cx, |shell, cx| shell.full_event(ev, window, cx));
            });
            let modal = self.modal_layer(window, cx);
            // La barre de titre est posée sur le lecteur : le fond flouté passe dessous.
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

        match layout {
            Layout::Narrow => root
                .child(self.title_bar(false, cx))
                .child(self.narrow(cx))
                .children(modal)
                .children(menu)
                .children(self.toast_layer(cx)),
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
                .children(self.drop_overlay(cx)),
        }
    }
}

/// Bandeau de résultat qui s'efface tout seul : 4 s pour une réussite,
/// 8 s pour une erreur (le temps de la lire).
#[derive(Debug, Default)]
struct Fade {
    shown: Option<(bool, String)>,
    since: Option<std::time::Instant>,
}

impl Fade {
    const OK: Duration = Duration::from_secs(4);
    const ERROR: Duration = Duration::from_secs(8);

    /// Efface `message` une fois son délai passé. Un nouveau message relance
    /// le délai. Renvoie `true` quand il vient d'être effacé (à redessiner).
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
        let mut msg = Some((true, "Ajouté".to_owned()));
        assert!(!fade.expire(&mut msg), "nouveau message : le délai démarre");
        assert!(!fade.expire(&mut msg), "trop tôt");
        fade.since = Some(std::time::Instant::now() - Fade::OK);
        assert!(fade.expire(&mut msg));
        assert_eq!(msg, None);
        // Une erreur reste plus longtemps.
        let mut err = Some((false, "Échec".to_owned()));
        fade.expire(&mut err);
        fade.since = Some(std::time::Instant::now() - Fade::OK);
        assert!(!fade.expire(&mut err));
        fade.since = Some(std::time::Instant::now() - Fade::ERROR);
        assert!(fade.expire(&mut err));
    }
}
