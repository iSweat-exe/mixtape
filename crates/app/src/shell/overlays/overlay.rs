//! Layers above the screen: modal dialogs and the context menu.
//!
//! One context menu for every target: its entries change with the target, the
//! role and the track's availability. The order stays play, organize, share, then
//! destructive actions at the bottom, separated and in red.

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

/// Dialog enter and exit durations, and menu enter duration (ms).
const MODAL_IN_MS: u64 = 240;
const MODAL_OUT_MS: u64 = 140;
const MENU_IN_MS: u64 = 130;

/// Tracks opens and closes to animate the layers: a dialog that just closed stays
/// displayed for `MODAL_OUT_MS` so it can fade out.
#[derive(Debug, Default)]
pub(in crate::shell) struct OverlayMotion {
    kind: Option<Discriminant<Modal>>,
    last: Option<Modal>,
    exit: Option<(Modal, u64)>,
    /// Changes on each dialog open (or type change).
    modal_gen: u64,
    /// Changes on each menu open.
    pub menu_gen: u64,
}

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
    /// Invitation to a shared playlist: role, single use, generated link.
    ShareLink {
        id: mixtape_p2p::PlaylistId,
        role: mixtape_p2p::Role,
        single_use: bool,
        link: Option<String>,
        /// Expiry: 0 = 24 h, 1 = 7 days, 2 = never.
        expiry: u8,
    },
    JoinLink,
    /// Start a listening session: invited friends, shared control.
    StartListen {
        selected: Vec<mixtape_p2p::PublicKey>,
        shared_control: bool,
        playlist: Option<mixtape_p2p::PlaylistId>,
    },
    /// Import: tracks without an equivalent, shown before finishing.
    ImportMissing,
    /// Two edits crossed on the same title.
    Merged {
        playlist: mixtape_p2p::PlaylistId,
        key: String,
    },
    /// Direct invitation received from a friend.
    Offer {
        playlist: mixtape_p2p::PlaylistId,
    },
    /// What's new, shown after an update.
    WhatsNew {
        slide: usize,
    },
    Shortcuts,
    /// From a friend's profile, Invite to a playlist: pick one of your own playlists.
    InviteToPlaylist {
        user: mixtape_p2p::PublicKey,
    },
    /// `yt-dlp` is missing to play a track: offers to install it.
    YtDlp,
}

/// What a context menu applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTarget {
    /// Row of the open playlist (index into `playlist_rows`).
    PlaylistRow(usize),
    /// Several selected rows (Shift-click, Ctrl-click).
    Selection,
    QueueRow(usize),
    Playlist(usize),
    /// Member of a shared playlist (index into `demo::members()`).
    Friend(usize),
    /// A service track (search, artist, album): see `menu_remote`.
    Remote,
}

/// Submenu opened to the right of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submenu {
    /// Pick a playlist, with search.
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
    /// Owner only: change a member's role, or kick or ban them from the playlist.
    SetEditor,
    SetReader,
    Kick,
    Ban,
    /// Add to the numbered playlist (submenu).
    AddTo(usize),
    NewPlaylist,
    /// Opens the "Add to playlist" dialog (several tracks at once).
    ManagePlaylists,
}

/// A menu row, before rendering.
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
    /// Identity header of a friend: (peer, status).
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
    /// Corner of the menu anchored at `position` (bottom right for a button at the bottom of the screen).
    pub corner: Anchor,
    pub submenu: Option<Submenu>,
    /// Keyboard-focused entry (index among clickable entries).
    pub focused: Option<usize>,
}

/// Text inputs for dialogs and menus.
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
        // Every keystroke re-renders (monogram preview, filters).
        let subscriptions = [&new_playlist, &add_query, &picker, &palette, &playlist_filter]
            .into_iter()
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, ev: &InputEvent, window, cx| {
                    match ev {
                        InputEvent::PressEnter { .. } => {
                            if matches!(this.layer.modal, Some(Modal::Palette { .. })) {
                                this.modal_event(Event::Confirm, window, cx);
                            }
                        }
                        _ => {
                            if let Some(Modal::Palette { selected }) = &mut this.layer.modal {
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

/// Public link of a track on its service.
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
    pub(in crate::shell) fn open_modal(
        &mut self,
        modal: Modal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layer.menu = None;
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
            _ => window.focus(&self.layer.overlay_focus, cx),
        }
        self.layer.modal = Some(modal);
        cx.notify();
    }

    pub(in crate::shell) fn close_overlays(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.layer.modal, Some(Modal::YtDlp)) {
            self.ytdlp_dialog_closed();
        }
        self.layer.modal = None;
        self.layer.menu = None;
        window.focus(&self.layer.overlay_focus, cx);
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

    /// Playlists a track can be added to (shared and local).
    pub(in crate::shell) fn playlist_choices(&self) -> Vec<(usize, PlaylistChoice)> {
        self.lib
            .playlists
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
        let Some(modal) = self.layer.modal.clone() else {
            return;
        };
        if ev == Event::Close {
            self.close_overlays(window, cx);
            return;
        }
        match (modal, ev) {
            (Modal::NewPlaylist { shared, .. }, Event::Pick(i)) => {
                self.draft.cover = None;
                self.layer.modal = Some(Modal::NewPlaylist { color: i, shared });
            }
            (Modal::NewPlaylist { color, .. }, Event::Set(shared)) => {
                self.layer.modal = Some(Modal::NewPlaylist { color, shared });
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
                self.layer.modal = Some(Modal::AddToPlaylist { track, tracks, checked });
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
                self.layer.modal = Some(Modal::Palette { selected: i });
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
                self.layer.modal = Some(Modal::Delete { playlist, for_all });
            }
            (Modal::Delete { playlist, for_all }, Event::Confirm) => {
                self.delete_playlist(playlist, for_all, cx);
                self.close_overlays(window, cx);
                self.navigate(Screen::Library, cx);
            }
            (Modal::Replace { row, .. }, Event::Set(remember)) => {
                self.layer.modal = Some(Modal::Replace { row, remember });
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
                self.layer.modal = Some(Modal::WhatsNew { slide });
            }
            (m @ (Modal::ShareLink { .. } | Modal::JoinLink), ev) => {
                self.sharing_modal_event(m, ev, window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// Call on every render: detects dialogs opening and closing (wherever `self.modal` is set) to animate the layer.
    pub(in crate::shell) fn track_overlays(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let kind = self.layer.modal.as_ref().map(std::mem::discriminant);
        if kind != self.layer.overlay.kind {
            self.layer.overlay.kind = kind;
            if kind.is_some() {
                self.layer.overlay.modal_gen = self.layer.overlay.modal_gen.wrapping_add(1);
                self.layer.overlay.exit = None;
            } else if let Some(previous) = self.layer.overlay.last.take() {
                let generation = self.layer.overlay.modal_gen;
                self.layer.overlay.exit = Some((previous, generation));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(MODAL_OUT_MS + 40)).await;
                    let _ = this.update(cx, |shell, cx| {
                        if shell.layer.overlay.exit.as_ref().is_some_and(|(_, g)| *g == generation)
                        {
                            shell.layer.overlay.exit = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
        self.layer.overlay.last = self.layer.modal.clone();
    }

    /// Dialog layer: a scrim, then the centered dialog. Fades in while rising; on close, the last dialog fades out without reacting to clicks.
    pub(in crate::shell) fn modal_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let leaving = self.layer.modal.is_none();
        let modal = match &self.layer.modal {
            Some(modal) => modal.clone(),
            None => self.layer.overlay.exit.as_ref()?.0.clone(),
        };
        let generation = self.layer.overlay.modal_gen;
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
                let choices: Vec<_> =
                    self.playback.outputs.iter().map(dialogs::OutputChoice::of).collect();
                dialogs::audio_output(&choices, self.selected_output(), &emit).into_any_element()
            }
            Modal::Delete { playlist, for_all } => {
                let p = self.lib.playlists.get(*playlist)?;
                let others = p.members.iter().filter(|m| !m.me).count();
                dialogs::delete_playlist(&p.title, others, *for_all, &emit, cx).into_any_element()
            }
            Modal::Replace { row, remember } => {
                let r = self.lib.playlist_rows.get(*row)?;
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
            // Same width as the dialog frame, otherwise it overflows and looks off-center.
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
        // Visibility progress (0 to 1) at normalized time `t`.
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
                    // The dialog rises 10 px on entry and stays still on exit.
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
            // Leaving: an overlay blocks clicks that would reach the dialog.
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
                if let Some(Modal::Palette { selected }) = self.layer.modal.clone() {
                    cx.stop_propagation();
                    let total = self.palette_items(cx).len().max(1);
                    let next = if key == "down" {
                        (selected + 1) % total
                    } else {
                        (selected + total - 1) % total
                    };
                    self.layer.modal = Some(Modal::Palette { selected: next });
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    pub(in crate::shell) fn open_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        corner: Anchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layer.overlay.menu_gen = self.layer.overlay.menu_gen.wrapping_add(1);
        self.layer.menu =
            Some(MenuState { target, position, corner, submenu: None, focused: None });
        self.inputs.picker.update(cx, |i, cx| i.set_value("", window, cx));
        window.focus(&self.layer.overlay_focus, cx);
        cx.notify();
    }

    /// Context menu of a service track (result row).
    pub(in crate::shell) fn open_remote_menu(
        &mut self,
        id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layer.menu_remote = Some(id);
        self.open_menu(MenuTarget::Remote, position, Anchor::TopLeft, window, cx);
    }

    /// Track targeted by the `Remote` menu, if it is still in the catalog.
    fn menu_remote_track(&self) -> Option<&crate::shell::search::RemoteTrack> {
        self.layer.menu_remote.as_ref().and_then(|id| self.services.catalog.get(id))
    }

    fn menu_specs(
        &self,
        target: MenuTarget,
    ) -> Vec<Spec> {
        use MenuAction::*;
        let can_edit = self
            .open_playlist_index()
            .and_then(|i| self.lib.playlists.get(i))
            .is_some_and(|p| p.can_edit());
        match target {
            MenuTarget::PlaylistRow(row) => {
                let Some(r) = self.lib.playlist_rows.get(row) else {
                    return Vec::new();
                };
                if matches!(r.state, RowState::NeedsPremium { .. })
                    && !self.services.spotify.can_stream()
                {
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
                let n = self.lib.selected_rows.len();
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
                let Some(p) = self.lib.playlists.get(index) else {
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
                    item(IconName::Pin, t!("menu-pin"), Pin)
                        .checked(self.lib.pinned.contains(&index)),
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
                    .and_then(|i| self.lib.playlists.get(i))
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
                    .and_then(|i| self.lib.playlists.get(i))
                    .map(|p| p.title.clone())
                    .unwrap_or_default();
                let muted = self.social.muted.contains(&m.user);
                // The owner manages the members of their playlist (not themselves).
                let manage = self
                    .open_playlist_index()
                    .and_then(|i| self.lib.playlists.get(i))
                    .is_some_and(|p| p.owner())
                    && !m.me
                    && m.role != mixtape_p2p::Role::Owner;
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
                            crate::shell::widgets::role_name(mixtape_p2p::Role::Editor),
                            SetEditor,
                        )
                        .detail(t!("invite-role-editor"))
                        .checked(m.role == mixtape_p2p::Role::Editor),
                    );
                    v.push(
                        item(
                            IconName::Headphones,
                            crate::shell::widgets::role_name(mixtape_p2p::Role::Reader),
                            SetReader,
                        )
                        .detail(t!("invite-role-reader"))
                        .checked(m.role == mixtape_p2p::Role::Reader),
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

    #[allow(clippy::expect_used, reason = "the menu is open when a key reaches it")]
    fn menu_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.layer.menu.clone() else {
            return;
        };
        // The submenu search field keeps its keys.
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
        let menu = self.layer.menu.as_mut().expect("menu is open");
        match key {
            "escape" => {
                if menu.submenu.is_some() {
                    menu.submenu = None;
                } else {
                    self.layer.menu = None;
                }
            }
            "down" => menu.focused = step(1),
            "up" => menu.focused = step(-1),
            "left" => menu.submenu = None,
            "right" | "enter" => {
                // Focus may point to an entry that disappeared if the menu changed.
                if let Some(action) = menu.focused.and_then(|f| actions.get(f)).map(|a| a.0)
                    && (key == "enter" || matches!(action, MenuAction::Open(_)))
                {
                    self.run_menu(action, window, cx);
                }
            }
            k if k.chars().count() == 1 && k.chars().all(char::is_alphabetic) => {
                // Jump to the next entry starting with this letter.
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
        self.lib
            .playlist_rows
            .get(row)
            .map(|r| format!("{} · {}", r.title, r.artist))
            .unwrap_or_default()
    }

    #[allow(clippy::cognitive_complexity, reason = "key handling: a single dispatch")]
    pub(in crate::shell) fn run_menu(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use MenuAction::*;
        let Some(state) = self.layer.menu.clone() else {
            return;
        };
        if let Open(sub) = action {
            if let Some(m) = self.layer.menu.as_mut() {
                m.submenu = Some(sub);
            }
            if sub == Submenu::Playlists {
                self.inputs.picker.update(cx, |i, cx| i.focus(window, cx));
            }
            cx.notify();
            return;
        }
        self.layer.menu = None;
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
                self.lib.selected_rows.clear();
            }
            (MenuTarget::Selection, Remove) => {
                let rows: Vec<usize> = self.lib.selected_rows.iter().copied().collect();
                self.remove_rows(rows, cx);
                self.lib.selected_rows.clear();
            }
            (MenuTarget::Selection, MoveUp | MoveDown) => {
                let mut rows: Vec<usize> = self.lib.selected_rows.iter().copied().collect();
                rows.sort_unstable();
                let up = action == MoveUp;
                if up && rows.first() == Some(&0)
                    || !up && rows.last().map(|r| r + 1) >= Some(self.lib.playlist_rows.len())
                {
                    // Already at the edge of the list.
                } else {
                    if !up {
                        rows.reverse();
                    }
                    for r in &rows {
                        let to = if up { r - 1 } else { r + 1 };
                        self.move_row(*r, to, cx);
                    }
                    self.lib.selected_rows =
                        rows.iter().map(|r| if up { r - 1 } else { r + 1 }).collect();
                }
            }
            (MenuTarget::PlaylistRow(row), CopyLink) => {
                if let Some(r) = self.lib.playlist_rows.get(row) {
                    cx.write_to_clipboard(ClipboardItem::new_string(track_link(&r.track)));
                }
            }
            (MenuTarget::PlaylistRow(row), SearchEquivalent | PlayOn(_)) => {
                self.open_modal(Modal::Replace { row, remember: true }, window, cx);
            }
            (MenuTarget::PlaylistRow(row), ViewArtist) => {
                let artist =
                    self.lib.playlist_rows.get(row).map(|r| r.artist.clone()).unwrap_or_default();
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
                    _ => t!("menu-selected", count = self.lib.selected_rows.len()),
                };
                let tracks = self.target_tracks(target);
                self.add_to_playlist_dialog(label, tracks, window, cx);
            }
            (MenuTarget::Playlist(i), Invite) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.open_share_link(id, window, cx);
                }
            }
            (MenuTarget::Playlist(i), CopyInvite) => self.copy_invite(i, cx),
            (MenuTarget::Playlist(i), Pin) => {
                if !self.lib.pinned.remove(&i) {
                    self.lib.pinned.insert(i);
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
                let playlist = self
                    .open_playlist_index()
                    .and_then(|i| self.lib.playlists.get(i))
                    .map(|p| p.id);
                self.open_start_listen(user, playlist, window, cx);
            }
            (MenuTarget::Playlist(i), SyncListen) => {
                let playlist = self.lib.playlists.get(i).map(|p| p.id);
                self.open_start_listen(None, playlist, window, cx);
            }
            (MenuTarget::Playlist(i), Play) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.play_shared(id, 0, cx);
                }
            }
            (MenuTarget::Playlist(i), ViewMembers) => self.open_lib_playlist(i, cx),
            (MenuTarget::Playlist(i), Activity) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.open_activity(id, cx);
                }
            }
            (MenuTarget::Playlist(i), Conflicts) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.navigate(Screen::SharedConflicts(id), cx);
                }
            }
            (MenuTarget::Playlist(i), EditDetails) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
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
                let id = self
                    .open_playlist_index()
                    .and_then(|p| self.lib.playlists.get(p))
                    .map(|p| p.id);
                if let (Some(id), Some(user)) = (id, self.member_key(i)) {
                    self.layer.menu = None;
                    self.shared_edit(cx, move |n| match action {
                        SetEditor => n.set_role(&id, user, Some(mixtape_p2p::Role::Editor)),
                        SetReader => n.set_role(&id, user, Some(mixtape_p2p::Role::Reader)),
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

    /// Renders the open menu (and its submenu), anchored to the cursor or the button.
    pub(in crate::shell) fn menu_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.layer.menu.clone()?;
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
                                && this.layer.menu.as_ref().is_some_and(|m| m.submenu != Some(sub))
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
        // The menu is anchored on its own: its position must not depend on the submenu.
        // With the submenu in the same block, opening it widened the block and the
        // window pushed it left, making the menu jump.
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
        // Top-left corner of the menu, as the window will place it.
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
            // On the right if there is room, otherwise on the left of the menu.
            let on_right = left + MENU_W + GAP + width + MARGIN <= vw;
            // Aligned with the entry that opens it, without leaving the window.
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
            .track_focus(&self.layer.overlay_focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.menu_key(ev, window, cx)),
            )
            .child(menu)
            .children(sub);
        Some(
            deferred(
                // The submenu overflows the menu, so an outside click is detected on a
                // full-screen layer that the menu and submenu cover.
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                        this.layer.menu = None;
                        cx.notify();
                    }))
                    .child(
                        anchored()
                            .position(state.position)
                            .anchor(state.corner)
                            .snap_to_window_with_margin(px(MARGIN))
                            .child(panel.with_animation(
                                ("menu-in", self.layer.overlay.menu_gen),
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

    /// Submenu: pick a playlist (with search) or a simple list.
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

pub(in crate::shell) fn role_label(role: mixtape_p2p::Role) -> String {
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
