//! Structure de l'application : barre de titre, barre latérale, zone centrale,
//! barre de lecture, et leurs variantes selon la largeur de la fenêtre.

mod narrow;
mod pages;
mod playback;
mod player_bar;
mod sidebar;

use std::time::Duration;

use mixtape_audio::{Player, Status};
use mixtape_core::Queue;
use mixtape_ui::chrome::TitleBar;
use mixtape_ui::components::{Ambient, Icon, Peer, PresenceStack};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use crate::demo::{self, DemoPlaylist, DemoTrack};
use crate::library::LocalTrack;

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
    Playlist(usize),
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
    /// Fichiers ajoutés par l'utilisateur ; la file y renvoie par index.
    library: Vec<LocalTrack>,
    queue: Queue,
    player: Option<mixtape_audio::Player>,
    /// Pourquoi la sortie audio n'a pas pu s'ouvrir.
    audio_error: Option<String>,
    /// Dernière erreur de lecture, affichée en bandeau.
    playback_error: Option<String>,
    status: Option<Status>,
    /// Identifiant du dernier chargement envoyé au moteur.
    current_load: u64,
    volume: f32,
    liked: bool,
    /// Fichiers en cours d'analyse (étiquettes, durée).
    analyzing: usize,
    demo_tracks: Vec<DemoTrack>,
    playlists: Vec<DemoPlaylist>,
    friends: Vec<Peer>,
    _subscriptions: Vec<Subscription>,
    _ticker: Task<()>,
}

const TICK: Duration = Duration::from_millis(200);

impl AppShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            let appearance = mixtape_ui::theme::appearance_of(window.appearance());
            mixtape_ui::theme::set_appearance(appearance, cx);
        });
        let mut subscriptions = vec![appearance];
        subscriptions.extend(mixtape_ui::observe_design(cx));

        // Lit l'état du moteur à intervalle régulier (position, fin de piste).
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |shell, cx| shell.tick(cx)).is_err() {
                    break;
                }
            }
        });

        let volume = 0.7;
        let (player, audio_error) = match Player::new() {
            Ok(p) => {
                p.set_volume(volume);
                (Some(p), None)
            }
            Err(e) => (None, Some(e.to_string())),
        };

        Self {
            screen: Screen::Home,
            library: Vec::new(),
            queue: Queue::new(),
            player,
            audio_error,
            playback_error: None,
            status: None,
            current_load: 0,
            volume,
            liked: false,
            analyzing: 0,
            demo_tracks: demo::tracks(),
            playlists: demo::playlists(),
            friends: demo::friends(),
            _subscriptions: subscriptions,
            _ticker: ticker,
        }
    }

    fn navigate(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        cx.notify();
    }

    fn online_friends(&self) -> Vec<Peer> {
        self.friends
            .iter()
            .filter(|p| p.online == Some(true))
            .cloned()
            .collect()
    }

    fn titlebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        TitleBar::new()
            .child(
                div()
                    .id("search")
                    .occlude()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(28.0))
                    .w(px(420.0))
                    .min_w_0()
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .bg(c.surface_raised.hsla())
                    .border_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .text_color(c.text_secondary.hsla())
                    .text_size(px(12.0))
                    .cursor_text()
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Search, cx)))
                    .child(Icon::new(IconName::Search).size(px(14.0)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(t!("search-placeholder")),
                    )
                    .child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(11.0))
                            .px(px(6.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(c.text_primary.alpha(0.07))
                            .child("Ctrl K"),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("presence")
                    .occlude()
                    .flex()
                    .items_center()
                    .pr(px(12.0))
                    .child(PresenceStack::new(self.online_friends()).max(3)),
            )
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let layout = Layout::for_width(window.viewport_size().width);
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
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.add_paths(paths.paths().to_vec(), cx);
            }))
            .child(Ambient::new().strength(if layout == Layout::Narrow { 0.75 } else { 1.0 }));

        match layout {
            Layout::Narrow => root.child(TitleBar::new()).child(self.narrow(cx)),
            Layout::Wide | Layout::Medium => root
                .child(self.titlebar(cx))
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
                .child(self.player_bar(layout, cx)),
        }
    }
}
