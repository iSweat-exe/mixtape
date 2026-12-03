//! Couches au-dessus de l'écran : dialogues modaux et menus contextuels.
//!
//! Un seul menu contextuel pour tous les contextes (maquette « Menus
//! contextuels ») : les entrées changent selon la cible, le rôle et la
//! disponibilité du titre, l'ordre reste lire, organiser, partager, puis les
//! actions destructrices en bas, séparées et en rouge.

use std::mem::Discriminant;
use std::rc::Rc;
use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_ui::components::{Avatar, Cover, Menu, MenuItem, Peer, TextField, menu_surface};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::motion::{out_cubic, out_quint, staggered};
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla};

use crate::dialogs::{self, Emit, Event, PlaylistChoice};
use crate::shell::collection::{PlaylistKind, RowState};
use crate::shell::{AppShell, Screen};

/// Durée de l'entrée d'un dialogue, de sa sortie, et de l'ouverture d'un menu (ms).
const MODAL_IN_MS: u64 = 240;
const MODAL_OUT_MS: u64 = 140;
const MENU_IN_MS: u64 = 130;

/// Suivi des ouvertures et fermetures pour animer les couches : un dialogue qui
/// vient de se fermer reste affiché `MODAL_OUT_MS` pour s'effacer.
#[derive(Debug, Default)]
pub(in crate::shell) struct OverlayMotion {
    kind: Option<Discriminant<Modal>>,
    last: Option<Modal>,
    exit: Option<(Modal, u64)>,
    /// Change à chaque ouverture (ou changement de type) de dialogue.
    modal_gen: u64,
    /// Change à chaque ouverture de menu.
    pub menu_gen: u64,
}

/// Dialogue ouvert.
#[derive(Debug, Clone, PartialEq)]
pub enum Modal {
    NewPlaylist {
        color: usize,
        shared: bool,
    },
    AddToPlaylist {
        track: String,
        tracks: Vec<TrackRef>,
        checked: Vec<bool>,
    },
    Palette {
        selected: usize,
    },
    Output,
    Delete {
        playlist: usize,
        for_all: bool,
    },
    Replace {
        row: usize,
        remember: bool,
    },
    /// Invitation à une playlist partagée : rôle, usage unique, lien généré.
    ShareLink {
        id: mixtape_sync::PlaylistId,
        role: mixtape_sync::Role,
        single_use: bool,
        link: Option<String>,
        /// Expiration : 0 = 24 h, 1 = 7 jours, 2 = jamais.
        expiry: u8,
    },
    /// Rejoindre une playlist par un lien d'invitation.
    JoinLink,
    /// Démarrer une session d'écoute : amis invités, contrôle partagé.
    StartListen {
        selected: Vec<mixtape_sync::PublicKey>,
        shared_control: bool,
        playlist: Option<mixtape_sync::PlaylistId>,
    },
    /// Import : pistes sans équivalent, avant de terminer.
    ImportMissing,
    /// Deux modifications se sont croisées sur le même titre.
    Merged {
        playlist: mixtape_sync::PlaylistId,
        key: String,
    },
    /// Invitation directe reçue d'un ami.
    Offer {
        playlist: mixtape_sync::PlaylistId,
    },
    /// Nouveautés, après une mise à jour.
    WhatsNew {
        slide: usize,
    },
    /// Raccourcis clavier (« ? »).
    Shortcuts,
    /// Fiche ami › Inviter dans une playlist : choix d'une playlist dont on est propriétaire.
    InviteToPlaylist {
        user: mixtape_sync::PublicKey,
    },
    /// `yt-dlp` manque pour lire un titre : proposition de l'installer.
    YtDlp,
}

/// Ce sur quoi porte un menu contextuel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTarget {
    /// Ligne de la playlist ouverte (index dans `playlist_rows`).
    PlaylistRow(usize),
    /// Plusieurs lignes sélectionnées (Maj clic, Ctrl clic).
    Selection,
    QueueRow(usize),
    Playlist(usize),
    /// Membre d'une playlist partagée (index dans `demo::members()`).
    Friend(usize),
    /// Piste d'un service (recherche, artiste, album) : voir `menu_remote`.
    Remote,
}

/// Sous-menu ouvert à droite d'une entrée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submenu {
    /// Choix d'une playlist, avec recherche.
    Playlists,
    Services,
    Share,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    PlayNow,
    PlayNext,
    AddToQueue,
    Open(Submenu),
    SaveSpotify,
    ViewArtist,
    ViewAlbum,
    CopyLink,
    Remove,
    PlayOn(ProviderId),
    SearchEquivalent,
    Notify,
    MoveUp,
    MoveDown,
    MoveFirst,
    MoveLast,
    Play,
    Shuffle,
    SyncListen,
    EditDetails,
    Invite,
    CopyInvite,
    ViewMembers,
    Pin,
    Leave,
    Delete,
    Activity,
    Conflicts,
    ViewProfile,
    SendPlaylist,
    Mute,
    Unfriend,
    Block,
    /// Propriétaire : rôle d'un membre, exclusion ou bannissement de la playlist.
    SetEditor,
    SetReader,
    Kick,
    Ban,
    /// Ajouter à la playlist numérotée (sous-menu).
    AddTo(usize),
    NewPlaylist,
    /// Ouvre le dialogue « Ajouter à une playlist » (plusieurs à la fois).
    ManagePlaylists,
}

/// Une ligne de menu, avant rendu.
#[derive(Debug, Clone)]
pub enum Spec {
    Item {
        icon: IconName,
        label: String,
        detail: Option<String>,
        shortcut: Option<String>,
        checked: bool,
        disabled: bool,
        danger: bool,
        action: MenuAction,
    },
    Separator,
    Header(String),
    Notice(String),
    /// En-tête d'identité d'un ami : (pair, statut).
    Identity(Peer, String),
}

fn item(
    icon: IconName,
    label: String,
    action: MenuAction,
) -> Spec {
    Spec::Item {
        icon,
        label,
        detail: None,
        shortcut: None,
        checked: false,
        disabled: false,
        danger: false,
        action,
    }
}

impl Spec {
    fn shortcut(
        mut self,
        key: String,
    ) -> Self {
        if let Spec::Item { shortcut, .. } = &mut self {
            *shortcut = Some(key);
        }
        self
    }
    fn detail(
        mut self,
        text: String,
    ) -> Self {
        if let Spec::Item { detail, .. } = &mut self {
            *detail = Some(text);
        }
        self
    }
    fn danger(mut self) -> Self {
        if let Spec::Item { danger, .. } = &mut self {
            *danger = true;
        }
        self
    }
    fn disabled(
        mut self,
        on: bool,
    ) -> Self {
        if let Spec::Item { disabled, .. } = &mut self {
            *disabled = on;
        }
        self
    }
    fn checked(
        mut self,
        on: bool,
    ) -> Self {
        if let Spec::Item { checked, .. } = &mut self {
            *checked = on;
        }
        self
    }
}

#[derive(Debug, Clone)]
pub struct MenuState {
    pub target: MenuTarget,
    pub position: Point<Pixels>,
    /// Coin du menu posé sur `position` (bas droit pour un bouton en bas d'écran).
    pub corner: Anchor,
    pub submenu: Option<Submenu>,
    /// Entrée active au clavier (index parmi les entrées cliquables).
    pub focused: Option<usize>,
}

/// Champs de saisie des dialogues et menus.
pub struct Inputs {
    pub new_playlist: Entity<InputState>,
    pub add_query: Entity<InputState>,
    pub picker: Entity<InputState>,
    pub palette: Entity<InputState>,
    pub playlist_filter: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl Inputs {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let mk = |placeholder: String, window: &mut Window, cx: &mut Context<AppShell>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let new_playlist = mk(t!("np-name-placeholder"), window, cx);
        let add_query = mk(t!("atp-search"), window, cx);
        let picker = mk(t!("atp-search"), window, cx);
        let palette = mk(t!("palette-placeholder"), window, cx);
        let playlist_filter = mk(t!("pl-filter"), window, cx);
        // Chaque frappe redessine (aperçu du monogramme, filtres).
        let subscriptions = [&new_playlist, &add_query, &picker, &palette, &playlist_filter]
            .into_iter()
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, ev: &InputEvent, window, cx| {
                    match ev {
                        InputEvent::PressEnter { .. } => {
                            if matches!(this.modal, Some(Modal::Palette { .. })) {
                                this.modal_event(Event::Confirm, window, cx);
                            }
                        }
                        _ => {
                            if let Some(Modal::Palette { selected }) = &mut this.modal {
                                *selected = 0;
                            }
                        }
                    }
                    cx.notify();
                })
            })
            .collect();
        Self {
            new_playlist,
            add_query,
            picker,
            palette,
            playlist_filter,
            _subscriptions: subscriptions,
        }
    }
}

/// Lien public d'une piste chez son service.
pub(in crate::shell) fn track_link(t: &TrackRef) -> String {
    match t.provider {
        ProviderId::Spotify => format!("https://open.spotify.com/track/{}", t.id),
        ProviderId::YtMusic => format!("https://music.youtube.com/watch?v={}", t.id),
        ProviderId::SoundCloud => format!("https://api.soundcloud.com/tracks/{}", t.id),
        ProviderId::AppleMusic => format!("https://music.apple.com/song/{}", t.id),
        ProviderId::Deezer => format!("https://www.deezer.com/track/{}", t.id),
        ProviderId::Tidal => format!("https://tidal.com/browse/track/{}", t.id),
        ProviderId::Local => t.title.clone().unwrap_or_else(|| t.id.clone()),
    }
}

impl AppShell {
    // ── Dialogues ─────────────────────────────────────────────────────────

    pub(in crate::shell) fn open_modal(
        &mut self,
        modal: Modal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        match &modal {
            Modal::NewPlaylist { shared, .. } => {
                let shared = *shared;
                self.inputs.new_playlist.update(cx, |i, cx| {
                    i.set_value("", window, cx);
                    i.focus(window, cx)
                });
                if let Some(s) = self.sharing.service_handle() {
                    self.social.friends = s.node().friends();
                }
                self.reset_draft(shared, window, cx);
            }
            Modal::AddToPlaylist { .. } => {
                self.inputs.add_query.update(cx, |i, cx| i.set_value("", window, cx));
            }
            Modal::Palette { .. } => {
                self.inputs.palette.update(cx, |i, cx| {
                    i.set_value("", window, cx);
                    i.focus(window, cx)
                });
            }
            _ => window.focus(&self.overlay_focus, cx),
        }
        self.modal = Some(modal);
        cx.notify();
    }

    pub(in crate::shell) fn close_overlays(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.modal, Some(Modal::YtDlp)) {
            self.ytdlp_dialog_closed();
        }
        self.modal = None;
        self.menu = None;
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    fn emitter(
        &self,
        cx: &mut Context<Self>,
    ) -> Emit {
        let this = cx.entity().downgrade();
        Rc::new(move |ev, window, cx| {
            let _ = this.update(cx, |shell, cx| shell.modal_event(ev, window, cx));
        })
    }

    /// Playlists où l'on peut ajouter un titre (partagées et locales).
    pub(in crate::shell) fn playlist_choices(&self) -> Vec<(usize, PlaylistChoice)> {
        self.playlists
            .iter()
            .enumerate()
            .filter(|(_, p)| p.kind != PlaylistKind::Imported)
            .map(|(i, p)| {
                let meta = match p.kind {
                    PlaylistKind::Local => t!("atp-meta-local", tracks = p.track_count),
                    _ => t!("atp-meta-shared", tracks = p.track_count, members = p.members.len()),
                };
                (
                    i,
                    PlaylistChoice {
                        monogram: p.monogram.to_owned(),
                        color: p.color,
                        title: p.title.to_owned(),
                        meta,
                    },
                )
            })
            .collect()
    }

    pub(in crate::shell) fn modal_event(
        &mut self,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(modal) = self.modal.clone() else {
            return;
        };
        if ev == Event::Close {
            self.close_overlays(window, cx);
            return;
        }
        match (modal, ev) {
            (Modal::NewPlaylist { shared, .. }, Event::Pick(i)) => {
                self.draft.cover = None;
                self.modal = Some(Modal::NewPlaylist { color: i, shared });
            }
            (Modal::NewPlaylist { color, .. }, Event::Set(shared)) => {
                self.modal = Some(Modal::NewPlaylist { color, shared });
            }
            (Modal::NewPlaylist { color, .. }, Event::Confirm) => {
                let name = self.inputs.new_playlist.read(cx).value().trim().to_owned();
                if !name.is_empty() {
                    self.close_overlays(window, cx);
                    self.create_from_draft(name, color, cx);
                }
            }
            (Modal::Offer { playlist }, ev) => self.offer_event(playlist, ev, window, cx),
            (Modal::Merged { playlist, key }, ev) => {
                self.merged_event(playlist, key, ev, window, cx)
            }
            (Modal::AddToPlaylist { track, tracks, mut checked }, Event::Toggle(i)) => {
                if let Some(b) = checked.get_mut(i) {
                    *b = !*b;
                }
                self.modal = Some(Modal::AddToPlaylist { track, tracks, checked });
            }
            (Modal::AddToPlaylist { .. }, Event::Secondary) => {
                self.open_modal(Modal::NewPlaylist { color: 3, shared: true }, window, cx);
            }
            (Modal::AddToPlaylist { checked, tracks, .. }, Event::Confirm) => {
                let choices = self.playlist_choices();
                for (k, (index, _)) in choices.iter().enumerate() {
                    if checked.get(k).copied().unwrap_or(false) {
                        self.add_tracks_to(*index, &tracks, cx);
                    }
                }
                self.close_overlays(window, cx);
            }
            (Modal::Palette { .. }, Event::Pick(i)) => {
                self.modal = Some(Modal::Palette { selected: i });
                self.modal_event(Event::Confirm, window, cx);
            }
            (Modal::Palette { selected }, Event::Confirm) => {
                let items = self.palette_items(cx);
                if let Some(it) = items.get(selected.min(items.len().saturating_sub(1))) {
                    self.run_palette(it.action.clone(), window, cx);
                }
            }
            (Modal::Output, Event::Pick(i)) => self.pick_output(i, cx),
            (Modal::Delete { playlist, .. }, Event::Set(for_all)) => {
                self.modal = Some(Modal::Delete { playlist, for_all });
            }
            (Modal::Delete { playlist, for_all }, Event::Confirm) => {
                self.delete_playlist(playlist, for_all, cx);
                self.close_overlays(window, cx);
                self.navigate(Screen::Library, cx);
            }
            (Modal::Replace { row, .. }, Event::Set(remember)) => {
                self.modal = Some(Modal::Replace { row, remember });
            }
            (Modal::Replace { row, remember }, Event::Confirm) => {
                let _ = (row, remember);
                self.accept_pending_match(cx);
                self.close_overlays(window, cx);
            }
            (Modal::Replace { .. }, Event::Secondary) => self.close_overlays(window, cx),
            (m @ (Modal::StartListen { .. } | Modal::InviteToPlaylist { .. }), ev) => {
                self.social_modal_event(m, ev, window, cx);
            }
            (Modal::ImportMissing, ev) => self.import_modal_event(ev, window, cx),
            (Modal::YtDlp, ev) => self.ytdlp_event(ev, window, cx),
            (Modal::WhatsNew { .. }, Event::Pick(slide)) => {
                self.modal = Some(Modal::WhatsNew { slide });
            }
            (m @ (Modal::ShareLink { .. } | Modal::JoinLink), ev) => {
                self.sharing_modal_event(m, ev, window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// À appeler à chaque rendu : repère l'ouverture et la fermeture des dialogues
    /// (quel que soit l'endroit qui pose `self.modal`) pour animer la couche.
    pub(in crate::shell) fn track_overlays(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let kind = self.modal.as_ref().map(std::mem::discriminant);
        if kind != self.overlay.kind {
            self.overlay.kind = kind;
            if kind.is_some() {
                self.overlay.modal_gen = self.overlay.modal_gen.wrapping_add(1);
                self.overlay.exit = None;
            } else if let Some(previous) = self.overlay.last.take() {
                let generation = self.overlay.modal_gen;
                self.overlay.exit = Some((previous, generation));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(MODAL_OUT_MS + 40)).await;
                    let _ = this.update(cx, |shell, cx| {
                        if shell.overlay.exit.as_ref().is_some_and(|(_, g)| *g == generation) {
                            shell.overlay.exit = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        self.overlay.last = self.modal.clone();
    }

    /// Couche des dialogues : voile, puis le dialogue centré. Entrée en fondu avec
    /// montée ; à la fermeture, le dernier dialogue s'efface (sans réagir aux clics).
    pub(in crate::shell) fn modal_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let leaving = self.modal.is_none();
        let modal = match &self.modal {
            Some(modal) => modal.clone(),
            None => self.overlay.exit.as_ref()?.0.clone(),
        };
        let generation = self.overlay.modal_gen;
        let reduced = cx.reduce_motion();
        let emit = self.emitter(cx);
        let dialog: AnyElement = match &modal {
            Modal::NewPlaylist { color, .. } => self.new_playlist_dialog(*color, &emit, cx),
            Modal::Offer { playlist } => self.offer_dialog(*playlist, &emit, cx)?,
            Modal::Merged { playlist, key } => self.merged_dialog(*playlist, key, &emit, cx)?,
            Modal::AddToPlaylist { track, checked, .. } => {
                let choices: Vec<_> = self.playlist_choices().into_iter().map(|(_, c)| c).collect();
                dialogs::add_to_playlist(
                    track,
                    &self.inputs.add_query,
                    &choices,
                    checked,
                    &emit,
                    cx,
                )
                .into_any_element()
            }
            Modal::Palette { selected } => self.palette_dialog(*selected, &emit, cx),
            Modal::Output => {
                let choices: Vec<_> = self.outputs.iter().map(dialogs::OutputChoice::of).collect();
                dialogs::audio_output(&choices, self.selected_output(), &emit).into_any_element()
            }
            Modal::Delete { playlist, for_all } => {
                let p = self.playlists.get(*playlist)?;
                let others = p.members.iter().filter(|m| !m.me).count();
                dialogs::delete_playlist(&p.title, others, *for_all, &emit, cx).into_any_element()
            }
            Modal::Replace { row, remember } => {
                let r = self.playlist_rows.get(*row)?;
                let duration = mixtape_ui::components::format_duration(r.duration_ms);
                let candidate = mixtape_ui::components::format_duration(r.duration_ms + 1000);
                let original = dialogs::Version {
                    provider: r.provider,
                    note: t!("replace-premium"),
                    title: r.title.clone(),
                    artist: r.artist.clone(),
                    duration,
                };
                let score = match r.state {
                    RowState::NeedsPremium { score } => score,
                    _ => 90,
                };
                let found = dialogs::Version {
                    provider: ProviderId::YtMusic,
                    note: t!("replace-score", score = score),
                    duration: candidate,
                    ..original.clone()
                };
                dialogs::replace_track(&original, &found, *remember, &emit, cx).into_any_element()
            }
            Modal::StartListen { .. } | Modal::InviteToPlaylist { .. } => {
                self.social_dialog(&modal, &emit, cx)?
            }
            Modal::ImportMissing => self.import_dialog(&emit, cx),
            Modal::WhatsNew { slide } => self.whats_new_dialog(*slide, &emit, cx),
            Modal::Shortcuts => self.shortcuts_dialog(&emit, cx),
            Modal::YtDlp => self.ytdlp_dialog(&emit, cx),
            Modal::ShareLink { .. } | Modal::JoinLink => self.sharing_dialog(&modal, &emit, cx)?,
        };
        let width = match modal {
            Modal::Palette { .. } => 560.0,
            Modal::Output | Modal::Delete { .. } => 520.0,
            // La même largeur que le cadre du dialogue : sinon il déborde et paraît décentré.
            Modal::Shortcuts => 860.0,
            _ => 580.0,
        };
        let top = matches!(modal, Modal::Palette { .. });
        let _ = window;
        let (ms, id) = match (leaving, reduced) {
            (true, _) => (MODAL_OUT_MS, format!("modal-out-{generation}")),
            (false, true) => (100, format!("modal-in-{generation}")),
            (false, false) => (MODAL_IN_MS, format!("modal-in-{generation}")),
        };
        // Progression de la visibilité (0 à 1) à l'instant normalisé `t`.
        let shown = move |t: f32| if leaving { 1.0 - out_cubic(t) } else { out_cubic(t) };
        let dialog = div()
            .relative()
            .w(px(width))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(dialog)
            .with_animation(
                ElementId::Name(format!("{id}-dialog").into()),
                Animation::new(Duration::from_millis(ms)),
                move |el, t| {
                    // Le dialogue monte de 10 px en arrivant, et ne bouge pas en partant.
                    let rise = if leaving || reduced {
                        0.0
                    } else {
                        (1.0 - out_quint(staggered(t, 30.0, ms as f32 - 30.0))) * 10.0
                    };
                    el.top(px(rise))
                },
            );
        let layer = div()
            .id("modal-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .when(top, |d| d.pt(px(120.0)))
            .when(!top, |d| d.justify_center())
            .bg(hsla(0.0, 0.0, 0.0, 0.55))
            .occlude()
            .when(!leaving, |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_overlays(window, cx)),
                )
                .capture_key_down(
                    cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        this.modal_key(ev, window, cx)
                    }),
                )
            })
            .child(dialog)
            // En partance : un calque arrête les clics qui atteindraient le dialogue.
            .when(leaving, |d| d.child(div().absolute().top_0().left_0().size_full().occlude()));
        Some(
            layer
                .with_animation(
                    ElementId::Name(id.into()),
                    Animation::new(Duration::from_millis(ms)),
                    move |el, t| el.opacity(shown(t)),
                )
                .into_any_element(),
        )
    }

    fn modal_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.close_overlays(window, cx);
            }
            key @ ("up" | "down") => {
                if let Some(Modal::Palette { selected }) = self.modal.clone() {
                    cx.stop_propagation();
                    let total = self.palette_items(cx).len().max(1);
                    let next = if key == "down" {
                        (selected + 1) % total
                    } else {
                        (selected + total - 1) % total
                    };
                    self.modal = Some(Modal::Palette { selected: next });
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    // ── Menus contextuels ────────────────────────────────────────────────

    pub(in crate::shell) fn open_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        corner: Anchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlay.menu_gen = self.overlay.menu_gen.wrapping_add(1);
        self.menu = Some(MenuState { target, position, corner, submenu: None, focused: None });
        self.inputs.picker.update(cx, |i, cx| i.set_value("", window, cx));
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    /// Menu contextuel d'une piste d'un service (ligne de résultat).
    pub(in crate::shell) fn open_remote_menu(
        &mut self,
        id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu_remote = Some(id);
        self.open_menu(MenuTarget::Remote, position, Anchor::TopLeft, window, cx);
    }

    /// Piste visée par le menu `Remote`, si elle est encore au catalogue.
    fn menu_remote_track(&self) -> Option<&crate::shell::search::RemoteTrack> {
        self.menu_remote.as_ref().and_then(|id| self.catalog.get(id))
    }

    fn menu_specs(
        &self,
        target: MenuTarget,
    ) -> Vec<Spec> {
        use MenuAction::*;
        let can_edit = self
            .open_playlist_index()
            .and_then(|i| self.playlists.get(i))
            .is_some_and(|p| p.can_edit());
        match target {
            MenuTarget::PlaylistRow(row) => {
                let Some(r) = self.playlist_rows.get(row) else {
                    return Vec::new();
                };
                if matches!(r.state, RowState::NeedsPremium { .. }) && !self.spotify.can_stream() {
                    let adder = r.added_by.clone().unwrap_or_else(|| t!("you"));
                    return vec![
                        Spec::Notice(t!("menu-unavailable-notice")),
                        item(
                            IconName::Play,
                            t!("menu-play-on", service = "YouTube Music"),
                            PlayOn(ProviderId::YtMusic),
                        )
                        .shortcut(t!("key-enter")),
                        item(
                            IconName::Play,
                            t!("menu-play-on", service = "SoundCloud"),
                            PlayOn(ProviderId::SoundCloud),
                        ),
                        item(IconName::PlayNext, t!("menu-add-queue"), AddToQueue).disabled(true),
                        Spec::Separator,
                        item(IconName::Search, t!("menu-find-equivalent"), SearchEquivalent),
                        item(IconName::Bell, t!("menu-notify", name = adder), Notify),
                        item(IconName::Link, t!("menu-copy-link"), CopyLink)
                            .shortcut(t!("key-ctrl-c")),
                        Spec::Separator,
                        item(IconName::Trash, t!("menu-remove-playlist"), Remove)
                            .shortcut(t!("key-delete"))
                            .danger()
                            .disabled(!can_edit),
                    ];
                }
                let mut v = vec![
                    item(IconName::Play, t!("menu-play-now"), PlayNow).shortcut(t!("key-enter")),
                    item(IconName::PlayNext, t!("menu-play-next"), PlayNext)
                        .shortcut(t!("key-alt-enter")),
                    item(IconName::Queue, t!("menu-add-queue"), AddToQueue).shortcut("Q".into()),
                    Spec::Separator,
                    item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                ];
                if r.provider == ProviderId::Spotify {
                    v.push(
                        item(IconName::Heart, t!("menu-save-spotify"), SaveSpotify)
                            .detail(t!("menu-save-spotify-detail")),
                    );
                }
                v.extend([
                    Spec::Separator,
                    item(IconName::External, t!("menu-listen-on"), Open(Submenu::Services)),
                    item(IconName::User, t!("menu-view-artist"), ViewArtist),
                    item(IconName::Album, t!("menu-view-album"), ViewAlbum),
                    Spec::Separator,
                    item(IconName::Share, t!("menu-share"), Open(Submenu::Share)),
                    item(IconName::Link, t!("menu-copy-link"), CopyLink).shortcut(t!("key-ctrl-c")),
                    Spec::Separator,
                    item(IconName::Trash, t!("menu-remove-playlist"), Remove)
                        .shortcut(t!("key-delete"))
                        .danger()
                        .disabled(!can_edit),
                ]);
                v
            }
            MenuTarget::Selection => {
                let n = self.selected_rows.len();
                vec![
                    Spec::Header(t!("menu-selected", count = n)),
                    item(IconName::PlayNext, t!("menu-play-next"), PlayNext),
                    item(IconName::Queue, t!("menu-add-queue"), AddToQueue).shortcut("Q".into()),
                    item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                    Spec::Separator,
                    item(IconName::ArrowUp, t!("menu-move-up"), MoveUp).shortcut(t!("key-alt-up")),
                    item(IconName::ArrowDown, t!("menu-move-down"), MoveDown)
                        .shortcut(t!("key-alt-down")),
                    Spec::Separator,
                    item(IconName::Trash, t!("menu-remove-n", count = n), Remove)
                        .shortcut(t!("key-delete"))
                        .danger(),
                ]
            }
            MenuTarget::Remote => {
                let Some(t) = self.menu_remote_track() else {
                    return Vec::new();
                };
                let mut v = vec![
                    item(IconName::Play, t!("menu-play-now"), PlayNow)
                        .shortcut(t!("key-enter"))
                        .disabled(!t.playable),
                    item(IconName::PlayNext, t!("menu-play-next"), PlayNext).disabled(!t.playable),
                    item(IconName::Queue, t!("menu-add-queue"), AddToQueue).disabled(!t.playable),
                    Spec::Separator,
                    item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                ];
                if t.artist_id.is_some() || t.album_id.is_some() {
                    v.push(Spec::Separator);
                }
                if t.artist_id.is_some() {
                    v.push(item(IconName::User, t!("menu-view-artist"), ViewArtist));
                }
                if t.album_id.is_some() {
                    v.push(item(IconName::Album, t!("menu-view-album"), ViewAlbum));
                }
                v
            }
            MenuTarget::QueueRow(_) => vec![
                item(IconName::Play, t!("menu-play-now"), PlayNow).shortcut(t!("key-enter")),
                item(IconName::ArrowUp, t!("menu-move-first"), MoveFirst)
                    .shortcut(t!("key-alt-up")),
                item(IconName::ArrowDown, t!("menu-move-last"), MoveLast)
                    .shortcut(t!("key-alt-down")),
                Spec::Separator,
                item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                Spec::Separator,
                item(IconName::Close, t!("menu-remove-queue"), Remove)
                    .shortcut(t!("key-delete"))
                    .danger(),
            ],
            MenuTarget::Playlist(index) => {
                let Some(p) = self.playlists.get(index) else {
                    return Vec::new();
                };
                let owner = p.owner();
                let online: Vec<&str> = p
                    .members
                    .iter()
                    .filter(|m| !m.me && m.online())
                    .map(|m| m.name.as_str())
                    .collect();
                let mut v = vec![
                    item(IconName::Play, t!("menu-play"), Play),
                    item(IconName::Shuffle, t!("menu-shuffle"), Shuffle),
                ];
                if p.kind == PlaylistKind::Shared {
                    let sync = item(IconName::Sync, t!("menu-sync"), SyncListen);
                    v.push(if online.is_empty() {
                        sync
                    } else {
                        sync.detail(t!("menu-sync-with", names = online.join(", ")))
                    });
                }
                v.push(Spec::Separator);
                if owner {
                    v.push(item(IconName::Edit, t!("menu-edit"), EditDetails));
                    v.push(item(IconName::UserPlus, t!("menu-invite"), Invite));
                    v.push(item(IconName::Link, t!("menu-copy-invite"), CopyInvite));
                } else {
                    v.push(item(IconName::Users, t!("menu-members"), ViewMembers));
                    v.push(
                        item(IconName::Link, t!("menu-copy-invite"), CopyInvite)
                            .detail(t!("menu-owner-only"))
                            .disabled(true),
                    );
                }
                v.push(item(IconName::List, t!("activity-title"), Activity));
                let conflicts = self
                    .sharing
                    .playlists()
                    .iter()
                    .find(|v| v.id == p.id)
                    .map_or(0, |v| v.rejections.len());
                v.push(item(
                    if conflicts > 0 { IconName::Warning } else { IconName::Check },
                    t!("conflicts-button", count = conflicts),
                    Conflicts,
                ));
                v.push(Spec::Separator);
                v.push(
                    item(IconName::Pin, t!("menu-pin"), Pin).checked(self.pinned.contains(&index)),
                );
                v.push(Spec::Separator);
                v.push(if owner {
                    item(IconName::Trash, t!("menu-delete-playlist"), Delete)
                        .shortcut(t!("key-delete"))
                        .danger()
                } else {
                    item(IconName::LogOut, t!("menu-leave"), Leave).danger()
                });
                v
            }
            MenuTarget::Friend(index) => {
                let Some(m) = self
                    .open_playlist_index()
                    .and_then(|i| self.playlists.get(i))
                    .and_then(|p| p.members.get(index))
                    .cloned()
                else {
                    return Vec::new();
                };
                let peer = crate::shell::widgets::peer_for(&m.name, &m.user, None);
                let name = m.name.clone();
                let online = m.online();
                let friend = self.social.friends.iter().find(|f| f.user == m.user);
                let service = friend
                    .and_then(|f| f.providers.first())
                    .and_then(|p| p.parse::<ProviderId>().ok())
                    .map(crate::shell::player_bar::provider_name);
                let status = match (online, service) {
                    (true, Some(s)) => t!("friend-online-on", service = s),
                    (true, None) => t!("net-online"),
                    _ => t!("presence-offline"),
                };
                let playlist = self
                    .open_playlist_index()
                    .and_then(|i| self.playlists.get(i))
                    .map(|p| p.title.clone())
                    .unwrap_or_default();
                let muted = self.social.muted.contains(&m.user);
                // Le propriétaire gère les membres de sa playlist (pas lui-même).
                let manage = self
                    .open_playlist_index()
                    .and_then(|i| self.playlists.get(i))
                    .is_some_and(|p| p.owner())
                    && !m.me
                    && m.role != mixtape_sync::Role::Owner;
                let mut v = vec![
                    Spec::Identity(peer.online(online), status),
                    item(IconName::User, t!("menu-profile"), ViewProfile),
                    item(IconName::Sync, t!("menu-listen-with", name = name.clone()), SyncListen)
                        .detail(t!("menu-listen-with-detail", playlist = playlist))
                        .disabled(!online),
                    item(IconName::Mail, t!("menu-send-playlist"), SendPlaylist),
                    item(IconName::Plus, t!("menu-invite-to"), Open(Submenu::Playlists)),
                    Spec::Separator,
                ];
                if manage {
                    v.push(Spec::Header(t!("menu-role-header")));
                    v.push(
                        item(
                            IconName::Edit,
                            crate::shell::widgets::role_name(mixtape_sync::Role::Editor),
                            SetEditor,
                        )
                        .detail(t!("invite-role-editor"))
                        .checked(m.role == mixtape_sync::Role::Editor),
                    );
                    v.push(
                        item(
                            IconName::Headphones,
                            crate::shell::widgets::role_name(mixtape_sync::Role::Reader),
                            SetReader,
                        )
                        .detail(t!("invite-role-reader"))
                        .checked(m.role == mixtape_sync::Role::Reader),
                    );
                    v.push(Spec::Separator);
                    v.push(item(IconName::LogOut, t!("menu-kick"), Kick).danger());
                    v.push(
                        item(IconName::Ban, t!("menu-ban"), Ban)
                            .detail(t!("menu-ban-detail"))
                            .danger(),
                    );
                    v.push(Spec::Separator);
                }
                v.push(item(IconName::Mute, t!("menu-mute"), Mute).checked(muted));
                v.push(Spec::Separator);
                v.push(item(IconName::Close, t!("menu-unfriend"), Unfriend).danger());
                v.push(item(IconName::Ban, t!("menu-block"), Block).danger());
                v
            }
        }
    }

    fn submenu_specs(
        &self,
        sub: Submenu,
    ) -> Vec<Spec> {
        use MenuAction::*;
        match sub {
            Submenu::Playlists => Vec::new(),
            Submenu::Services => [ProviderId::Spotify, ProviderId::YtMusic, ProviderId::SoundCloud]
                .into_iter()
                .map(|p| item(IconName::External, crate::shell::provider_label(p), PlayOn(p)))
                .collect(),
            Submenu::Share => {
                vec![item(IconName::Link, t!("menu-copy-link"), CopyLink)]
            }
        }
    }

    fn actions_of(specs: &[Spec]) -> Vec<(MenuAction, bool, String)> {
        specs
            .iter()
            .filter_map(|s| match s {
                Spec::Item { action, disabled, label, .. } => {
                    Some((*action, *disabled, label.clone()))
                }
                _ => None,
            })
            .collect()
    }

    #[allow(clippy::expect_used, reason = "le menu est ouvert quand une touche lui parvient")]
    fn menu_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.menu.clone() else {
            return;
        };
        // Le champ de recherche du sous-menu garde ses touches.
        if state.submenu == Some(Submenu::Playlists)
            && self.inputs.picker.read(cx).focus_handle(cx).is_focused(window)
            && ev.keystroke.key != "escape"
        {
            return;
        }
        let actions = Self::actions_of(&self.menu_specs(state.target));
        let enabled: Vec<usize> = (0..actions.len()).filter(|&i| !actions[i].1).collect();
        let key = ev.keystroke.key.as_str();
        let step = |dir: isize| -> Option<usize> {
            let pos = state.focused.and_then(|f| enabled.iter().position(|&i| i == f));
            let n = enabled.len() as isize;
            if n == 0 {
                return None;
            }
            let next = match pos {
                Some(p) => (p as isize + dir).rem_euclid(n),
                None if dir > 0 => 0,
                None => n - 1,
            };
            Some(enabled[next as usize])
        };
        let menu = self.menu.as_mut().expect("menu ouvert");
        match key {
            "escape" => {
                if menu.submenu.is_some() {
                    menu.submenu = None;
                } else {
                    self.menu = None;
                }
            }
            "down" => menu.focused = step(1),
            "up" => menu.focused = step(-1),
            "left" => menu.submenu = None,
            "right" | "enter" => {
                // Le focus peut viser une entrée disparue si le menu a changé.
                if let Some(action) = menu.focused.and_then(|f| actions.get(f)).map(|a| a.0)
                    && (key == "enter" || matches!(action, MenuAction::Open(_)))
                {
                    self.run_menu(action, window, cx);
                }
            }
            k if k.chars().count() == 1 && k.chars().all(char::is_alphabetic) => {
                // Saut par lettre : entrée suivante qui commence par cette lettre.
                let letter = k.to_lowercase();
                let start = menu.focused.map_or(0, |f| f + 1);
                let found = (0..actions.len())
                    .map(|i| (start + i) % actions.len())
                    .find(|&i| !actions[i].1 && actions[i].2.to_lowercase().starts_with(&letter));
                if found.is_some() {
                    menu.focused = found;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn row_title(
        &self,
        row: usize,
    ) -> String {
        self.playlist_rows
            .get(row)
            .map(|r| format!("{} · {}", r.title, r.artist))
            .unwrap_or_default()
    }

    #[allow(clippy::cognitive_complexity, reason = "gestion de touches : un seul aiguillage")]
    pub(in crate::shell) fn run_menu(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use MenuAction::*;
        let Some(state) = self.menu.clone() else {
            return;
        };
        if let Open(sub) = action {
            if let Some(m) = self.menu.as_mut() {
                m.submenu = Some(sub);
            }
            if sub == Submenu::Playlists {
                self.inputs.picker.update(cx, |i, cx| i.focus(window, cx));
            }
            cx.notify();
            return;
        }
        self.menu = None;
        match (state.target, action) {
            (MenuTarget::QueueRow(i), PlayNow) => self.play_queue_index(i, cx),
            (MenuTarget::PlaylistRow(row), PlayNow) => {
                if let Screen::Shared(id) = self.screen {
                    self.play_shared(id, row, cx);
                }
            }
            (
                target @ (MenuTarget::PlaylistRow(_) | MenuTarget::Selection | MenuTarget::Remote),
                PlayNext | AddToQueue,
            ) => {
                let tracks = self.target_tracks(target);
                self.queue_tracks(tracks, action == PlayNext, cx);
            }
            (MenuTarget::Remote, PlayNow | ViewArtist | ViewAlbum) => {
                let Some(t) = self.menu_remote_track().cloned() else {
                    return;
                };
                match action {
                    PlayNow => self.play_remote(&t.id, cx),
                    ViewArtist => {
                        if let Some(id) = t.artist_id {
                            self.open_artist(id, cx);
                        }
                    }
                    _ => {
                        if let Some(id) = t.album_id {
                            self.open_album(id, cx);
                        }
                    }
                }
            }
            (MenuTarget::QueueRow(i), MoveFirst) => {
                let to = self.queue.current_index().map_or(0, |c| c + 1);
                self.move_in_queue(i, to.min(self.queue.len().saturating_sub(1)), cx)
            }
            (MenuTarget::QueueRow(i), MoveLast) => {
                self.move_in_queue(i, self.queue.len().saturating_sub(1), cx)
            }
            (MenuTarget::QueueRow(i), Remove) => self.remove_from_queue(i, cx),
            (MenuTarget::PlaylistRow(row), Remove) => {
                self.remove_rows(vec![row], cx);
                self.selected_rows.clear();
            }
            (MenuTarget::Selection, Remove) => {
                let rows: Vec<usize> = self.selected_rows.iter().copied().collect();
                self.remove_rows(rows, cx);
                self.selected_rows.clear();
            }
            (MenuTarget::Selection, MoveUp | MoveDown) => {
                let mut rows: Vec<usize> = self.selected_rows.iter().copied().collect();
                rows.sort_unstable();
                let up = action == MoveUp;
                if up && rows.first() == Some(&0)
                    || !up && rows.last().map(|r| r + 1) >= Some(self.playlist_rows.len())
                {
                    // Déjà en bord de liste.
                } else {
                    if !up {
                        rows.reverse();
                    }
                    for r in &rows {
                        let to = if up { r - 1 } else { r + 1 };
                        self.move_row(*r, to, cx);
                    }
                    self.selected_rows =
                        rows.iter().map(|r| if up { r - 1 } else { r + 1 }).collect();
                }
            }
            (MenuTarget::PlaylistRow(row), CopyLink) => {
                if let Some(r) = self.playlist_rows.get(row) {
                    cx.write_to_clipboard(ClipboardItem::new_string(track_link(&r.track)));
                }
            }
            (MenuTarget::PlaylistRow(row), SearchEquivalent | PlayOn(_)) => {
                self.open_modal(Modal::Replace { row, remember: true }, window, cx);
            }
            (MenuTarget::PlaylistRow(row), ViewArtist) => {
                let artist =
                    self.playlist_rows.get(row).map(|r| r.artist.clone()).unwrap_or_default();
                self.open_search(window, cx);
                self.search.input.update(cx, |i, cx| i.set_value(artist, window, cx));
            }
            (target, AddTo(index)) => {
                let tracks = self.target_tracks(target);
                self.add_tracks_to(index, &tracks, cx);
            }
            (
                MenuTarget::PlaylistRow(_)
                | MenuTarget::Selection
                | MenuTarget::QueueRow(_)
                | MenuTarget::Remote,
                NewPlaylist,
            ) => {
                self.open_modal(Modal::NewPlaylist { color: 3, shared: true }, window, cx);
            }
            (target, ManagePlaylists) => {
                let label = match target {
                    MenuTarget::PlaylistRow(row) => self.row_title(row),
                    MenuTarget::QueueRow(i) => self
                        .queue
                        .tracks()
                        .get(i)
                        .and_then(|t| self.display(t))
                        .map(|d| format!("{} · {}", d.title, d.artist))
                        .unwrap_or_default(),
                    MenuTarget::Remote => self
                        .menu_remote_track()
                        .map(|t| format!("{} · {}", t.title, t.artist))
                        .unwrap_or_default(),
                    _ => t!("menu-selected", count = self.selected_rows.len()),
                };
                let tracks = self.target_tracks(target);
                self.add_to_playlist_dialog(label, tracks, window, cx);
            }
            (MenuTarget::Playlist(i), Invite) => {
                if let Some(id) = self.playlists.get(i).map(|p| p.id) {
                    self.open_share_link(id, window, cx);
                }
            }
            (MenuTarget::Playlist(i), CopyInvite) => self.copy_invite(i, cx),
            (MenuTarget::Playlist(i), Pin) => {
                if !self.pinned.remove(&i) {
                    self.pinned.insert(i);
                }
            }
            (MenuTarget::Playlist(i), Delete) => {
                self.open_modal(Modal::Delete { playlist: i, for_all: true }, window, cx);
            }
            (MenuTarget::Playlist(i), Leave) => {
                self.open_modal(Modal::Delete { playlist: i, for_all: false }, window, cx);
            }
            (MenuTarget::Friend(i), SyncListen) => {
                let user = self.member_key(i);
                let playlist =
                    self.open_playlist_index().and_then(|i| self.playlists.get(i)).map(|p| p.id);
                self.open_start_listen(user, playlist, window, cx);
            }
            (MenuTarget::Playlist(i), SyncListen) => {
                let playlist = self.playlists.get(i).map(|p| p.id);
                self.open_start_listen(None, playlist, window, cx);
            }
            (MenuTarget::Playlist(i), Play) => {
                if let Some(id) = self.playlists.get(i).map(|p| p.id) {
                    self.play_shared(id, 0, cx);
                }
            }
            (MenuTarget::Playlist(i), ViewMembers) => self.open_lib_playlist(i, cx),
            (MenuTarget::Playlist(i), Activity) => {
                if let Some(id) = self.playlists.get(i).map(|p| p.id) {
                    self.open_activity(id, cx);
                }
            }
            (MenuTarget::Playlist(i), Conflicts) => {
                if let Some(id) = self.playlists.get(i).map(|p| p.id) {
                    self.navigate(Screen::SharedConflicts(id), cx);
                }
            }
            (MenuTarget::Playlist(i), EditDetails) => {
                if let Some(id) = self.playlists.get(i).map(|p| p.id) {
                    self.open_playlist_edit(id, window, cx);
                }
            }
            (MenuTarget::Friend(i), ViewProfile) => {
                if let Some(user) = self.member_key(i) {
                    self.navigate(Screen::Friend(user), cx);
                }
            }
            (MenuTarget::Friend(i), SendPlaylist) => {
                if let Some(user) = self.member_key(i) {
                    self.open_modal(Modal::InviteToPlaylist { user }, window, cx);
                }
            }
            (MenuTarget::Friend(i), Mute) => {
                if let Some(user) = self.member_key(i)
                    && !self.social.muted.remove(&user)
                {
                    self.social.muted.insert(user);
                }
            }
            (MenuTarget::Friend(i), SetEditor | SetReader | Kick | Ban) => {
                let id =
                    self.open_playlist_index().and_then(|p| self.playlists.get(p)).map(|p| p.id);
                if let (Some(id), Some(user)) = (id, self.member_key(i)) {
                    self.menu = None;
                    self.shared_edit(cx, move |n| match action {
                        SetEditor => n.set_role(&id, user, Some(mixtape_sync::Role::Editor)),
                        SetReader => n.set_role(&id, user, Some(mixtape_sync::Role::Reader)),
                        Kick => n.set_role(&id, user, None),
                        _ => n.ban(&id, user),
                    });
                }
            }
            (MenuTarget::Friend(i), Unfriend | Block) => {
                if let Some(user) = self.member_key(i) {
                    if action == Block {
                        self.social.muted.insert(user);
                    }
                    self.remove_friend(user, cx);
                }
            }
            (MenuTarget::Playlist(_), Shuffle) => self.toggle_shuffle(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Rend le menu ouvert (et son sous-menu), ancré au curseur ou au bouton.
    pub(in crate::shell) fn menu_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.menu.clone()?;
        let specs = self.menu_specs(state.target);
        let theme = cx.theme();
        let c = &theme.colors;
        let max_h = f32::from(window.viewport_size().height) * 0.7;
        let mut menu = Menu::new("context-menu").width(260.0).max_height(max_h);
        let mut index = 0;
        let mut sub_offset: f32 = 0.0;
        let mut y = 6.0;
        for spec in specs {
            match spec {
                Spec::Item {
                    icon,
                    label,
                    detail,
                    shortcut,
                    checked,
                    disabled,
                    danger,
                    action,
                } => {
                    let open = matches!(action, MenuAction::Open(s) if Some(s) == state.submenu);
                    if open {
                        sub_offset = y;
                    }
                    y += if detail.is_some() { 44.0 } else { 33.0 };
                    let mut it = MenuItem::new(("menu-item", index), label)
                        .icon(icon)
                        .checked(checked)
                        .disabled(disabled)
                        .danger(danger)
                        .open(open)
                        .submenu(matches!(action, MenuAction::Open(_)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.run_menu(action, window, cx)
                        }));
                    if let MenuAction::Open(sub) = action {
                        it = it.on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                            if *hovered
                                && this.menu.as_ref().is_some_and(|m| m.submenu != Some(sub))
                            {
                                this.run_menu(MenuAction::Open(sub), window, cx);
                            }
                        }));
                    }
                    if state.focused == Some(index) {
                        it = it.forced(mixtape_ui::components::ForcedState::Focus);
                    }
                    if let Some(d) = detail {
                        it = it.detail(d);
                    }
                    if let Some(s) = shortcut {
                        it = it.shortcut(s);
                    }
                    menu = menu.item(it);
                    index += 1;
                }
                Spec::Separator => {
                    y += 11.0;
                    menu = menu.separator();
                }
                Spec::Header(text) => {
                    y += 26.0;
                    menu = menu.header(text);
                }
                Spec::Notice(text) => {
                    y += 58.0;
                    menu = menu.notice(text);
                }
                Spec::Identity(peer, status) => {
                    y += 56.0;
                    let name = peer.name.clone();
                    menu = menu.element(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .px(px(8.0))
                            .pt(px(4.0))
                            .pb(px(10.0))
                            .mb(px(4.0))
                            .border_b_1()
                            .border_color(c.text_primary.alpha(0.08))
                            .child(Avatar::new(Peer { online: None, ..peer }).diameter(30.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(c.success.hsla())
                                            .child(status),
                                    ),
                            ),
                    );
                }
            }
        }
        // Le menu est ancré seul : sa position ne dépend pas du sous-menu. Avec le
        // sous-menu dans le même bloc, ouvrir celui-ci élargissait le bloc et la
        // fenêtre le repoussait vers la gauche, ce qui faisait sauter le menu.
        const MENU_W: f32 = 260.0;
        const MARGIN: f32 = 8.0;
        const GAP: f32 = 4.0;
        let (vw, vh) = {
            let v = window.viewport_size();
            (f32::from(v.width), f32::from(v.height))
        };
        let menu_h = (y + 7.0).min(max_h);
        let right_aligned = matches!(state.corner, Anchor::TopRight | Anchor::BottomRight);
        let bottom_aligned = matches!(state.corner, Anchor::BottomLeft | Anchor::BottomRight);
        // Coin haut gauche du menu, tel que la fenêtre le laissera.
        let left = (f32::from(state.position.x) - if right_aligned { MENU_W } else { 0.0 })
            .clamp(MARGIN, (vw - MENU_W - MARGIN).max(MARGIN));
        let top = (f32::from(state.position.y) - if bottom_aligned { menu_h } else { 0.0 })
            .clamp(MARGIN, (vh - menu_h - MARGIN).max(MARGIN));
        let sub = state.submenu.map(|s| {
            let (width, height) = match s {
                Submenu::Playlists => {
                    (240.0, (self.playlist_choices().len() as f32 * 40.0).min(220.0) + 130.0)
                }
                _ => (230.0, 12.0 + 33.0 * self.submenu_specs(s).len() as f32),
            };
            // À droite s'il y a la place, sinon à gauche du menu.
            let on_right = left + MENU_W + GAP + width + MARGIN <= vw;
            // Aligné sur l'entrée qui l'ouvre, sans sortir de la fenêtre.
            let offset = (sub_offset - 6.0).min(vh - MARGIN - top - height).max(MARGIN - top);
            div()
                .absolute()
                .top(px(offset))
                .when(on_right, |d| d.left(px(MENU_W + GAP)))
                .when(!on_right, |d| d.right(px(MENU_W + GAP)))
                .occlude()
                .child(self.submenu_panel(s, cx))
        });
        let reduced_menu = cx.reduce_motion();
        let panel = div()
            .id("menu-layer")
            .relative()
            .w(px(MENU_W))
            .occlude()
            .track_focus(&self.overlay_focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.menu_key(ev, window, cx)),
            )
            .child(menu)
            .children(sub);
        Some(
            deferred(
                // Le sous-menu déborde du menu : un clic « dehors » se détecte donc
                // sur un calque plein écran, que le menu et le sous-menu masquent.
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }))
                    .child(
                        anchored()
                            .position(state.position)
                            .anchor(state.corner)
                            .snap_to_window_with_margin(px(MARGIN))
                            .child(panel.with_animation(
                                ("menu-in", self.overlay.menu_gen),
                                Animation::new(Duration::from_millis(if cx.reduce_motion() {
                                    100
                                } else {
                                    MENU_IN_MS
                                })),
                                move |el, t| {
                                    let p = out_quint(t);
                                    el.opacity(p).top(px(if reduced_menu {
                                        0.0
                                    } else {
                                        (1.0 - p) * 6.0
                                    }))
                                },
                            )),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// Sous-menu : choix d'une playlist (avec recherche) ou liste simple.
    fn submenu_panel(
        &self,
        sub: Submenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if sub != Submenu::Playlists {
            let mut menu = Menu::new("submenu").width(230.0);
            for (i, spec) in self.submenu_specs(sub).into_iter().enumerate() {
                menu = match spec {
                    Spec::Item { icon, label, action, .. } => menu.item(
                        MenuItem::new(("submenu-item", i), label).icon(icon).on_click(cx.listener(
                            move |this, _, window, cx| this.run_menu(action, window, cx),
                        )),
                    ),
                    _ => menu.separator(),
                };
            }
            return menu.into_any_element();
        }
        let theme = cx.theme();
        let c = &theme.colors;
        let q = self.inputs.picker.read(cx).value().to_lowercase();
        let choices = self.playlist_choices();
        let hover = c.text_primary.alpha(0.06);
        let rows = choices
            .iter()
            .filter(|(_, p)| q.is_empty() || p.title.to_lowercase().contains(&q))
            .map(|(index, p)| {
                let index = *index;
                div()
                    .id(("picker-row", index))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_menu(MenuAction::AddTo(index), window, cx)
                    }))
                    .child(
                        Cover::new(p.monogram.clone(), p.color)
                            .image(None)
                            .size(px(26.0))
                            .radius(px(5.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(p.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(p.meta.clone()),
                            ),
                    )
            })
            .collect::<Vec<_>>();
        menu_surface(cx)
            .w(px(240.0))
            .gap(px(4.0))
            .child(TextField::new(&self.inputs.picker).icon(IconName::Search))
            .child(
                div()
                    .id("picker-list")
                    .flex()
                    .flex_col()
                    .max_h(px(220.0))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(div().my(px(3.0)).mx(px(6.0)).h(px(1.0)).bg(c.text_primary.alpha(0.08)))
            .child(
                MenuItem::new("picker-new", t!("menu-new-playlist"))
                    .icon(IconName::Plus)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run_menu(MenuAction::NewPlaylist, window, cx)
                    })),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px(px(10.0))
                    .pt(px(2.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("menu-already-in", count = 2))
                    .child(
                        div()
                            .id("picker-manage")
                            .cursor_pointer()
                            .underline()
                            .hover(|s| s.text_color(white()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_menu(MenuAction::ManagePlaylists, window, cx)
                            }))
                            .child(t!("menu-manage")),
                    ),
            )
            .into_any_element()
    }

    pub(in crate::shell) fn add_to_playlist_dialog(
        &mut self,
        track: String,
        tracks: Vec<TrackRef>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = self.playlist_choices().len();
        let mut checked = vec![false; n];
        if let Some(first) = checked.first_mut() {
            *first = true;
        }
        self.open_modal(Modal::AddToPlaylist { track, tracks, checked }, window, cx);
    }
}

/// Libellé d'un rôle de membre.
pub(in crate::shell) fn role_label(role: mixtape_sync::Role) -> String {
    crate::shell::widgets::role_name(role)
}

#[cfg(test)]
mod tests {
    use super::track_link;
    use mixtape_core::{ProviderId, TrackRef};

    #[test]
    fn links() {
        assert_eq!(
            track_link(&TrackRef::new(ProviderId::YtMusic, "abc")),
            "https://music.youtube.com/watch?v=abc"
        );
        assert_eq!(
            track_link(&TrackRef::new(ProviderId::Spotify, "x1")),
            "https://open.spotify.com/track/x1"
        );
    }
}
