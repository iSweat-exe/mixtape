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

mod menu;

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
                        image: self.playlist_image(p),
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
