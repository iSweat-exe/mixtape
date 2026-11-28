//! Couches au-dessus de l'écran : dialogues modaux et menus contextuels.
//!
//! Un seul menu contextuel pour tous les contextes (maquette « Menus
//! contextuels ») : les entrées changent selon la cible, le rôle et la
//! disponibilité du titre, l'ordre reste lire, organiser, partager, puis les
//! actions destructrices en bas, séparées et en rouge.

use std::rc::Rc;

use mixtape_core::ProviderId;
use mixtape_ui::components::{Avatar, Cover, Menu, MenuItem, Peer, TextField, menu_surface};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla};

use super::{AppShell, Screen};
use crate::demo::{self, OUTPUTS, PlaylistKind, RowState};
use crate::dialogs::{self, Emit, Event, PlaylistChoice};

/// Dialogue ouvert.
#[derive(Debug, Clone, PartialEq)]
pub enum Modal {
    NewPlaylist {
        color: usize,
        shared: bool,
    },
    AddToPlaylist {
        track: String,
        checked: Vec<bool>,
    },
    Share {
        playlist: usize,
        removed: Vec<usize>,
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
    },
    /// Rejoindre une playlist par un lien d'invitation.
    JoinLink,
    /// Édition du titre et de la description d'une playlist partagée.
    EditShared {
        id: mixtape_sync::PlaylistId,
    },
    /// Démarrer une session d'écoute : amis invités, contrôle partagé.
    StartListen {
        selected: Vec<mixtape_sync::PublicKey>,
        shared_control: bool,
        playlist: Option<mixtape_sync::PlaylistId>,
    },
    /// Fiche ami › Inviter dans une playlist : choix d'une playlist dont on est propriétaire.
    InviteToPlaylist {
        user: mixtape_sync::PublicKey,
    },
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
    ViewProfile,
    SendPlaylist,
    Mute,
    Unfriend,
    Block,
    /// Ajouter à la playlist numérotée (sous-menu).
    AddTo(usize),
    NewPlaylist,
    /// Ouvre le dialogue « Ajouter à une playlist » (plusieurs à la fois).
    ManagePlaylists,
    SendTo(usize),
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

fn item(icon: IconName, label: String, action: MenuAction) -> Spec {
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
    fn shortcut(mut self, key: String) -> Self {
        if let Spec::Item { shortcut, .. } = &mut self {
            *shortcut = Some(key);
        }
        self
    }
    fn detail(mut self, text: String) -> Self {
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
    fn disabled(mut self, on: bool) -> Self {
        if let Spec::Item { disabled, .. } = &mut self {
            *disabled = on;
        }
        self
    }
    fn checked(mut self, on: bool) -> Self {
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
    pub fn new(window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        let mk = |placeholder: String, window: &mut Window, cx: &mut Context<AppShell>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let new_playlist = mk(t!("np-name-placeholder"), window, cx);
        let add_query = mk(t!("atp-search"), window, cx);
        let picker = mk(t!("atp-search"), window, cx);
        let palette = mk(t!("palette-placeholder"), window, cx);
        let playlist_filter = mk(t!("pl-filter"), window, cx);
        // Chaque frappe redessine (aperçu du monogramme, filtres).
        let subscriptions = [
            &new_playlist,
            &add_query,
            &picker,
            &palette,
            &playlist_filter,
        ]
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

/// Lien d'invitation d'une playlist (`mixtape://join/rd-7Kq2x9`).
fn invite_link(monogram: &str, index: usize) -> String {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut seed = 0x9E37_79B9_u64.wrapping_mul(index as u64 + 7);
    let code: String = (0..6)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ALPHABET[(seed >> 33) as usize % ALPHABET.len()] as char
        })
        .collect();
    let slug: String = monogram
        .chars()
        .flat_map(char::to_lowercase)
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!(
        "mixtape://join/{}-{code}",
        if slug.is_empty() { "pl" } else { &slug }
    )
}

fn track_link(title: &str) -> String {
    let slug: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("mixtape://track/{}", slug.trim_matches('-'))
}

impl AppShell {
    // ── Dialogues ─────────────────────────────────────────────────────────

    pub(super) fn open_modal(&mut self, modal: Modal, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        match &modal {
            Modal::NewPlaylist { .. } => {
                self.inputs.new_playlist.update(cx, |i, cx| {
                    i.set_value("", window, cx);
                    i.focus(window, cx)
                });
            }
            Modal::AddToPlaylist { .. } => {
                self.inputs
                    .add_query
                    .update(cx, |i, cx| i.set_value("", window, cx));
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

    pub(super) fn close_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        self.menu = None;
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    fn emitter(&self, cx: &mut Context<Self>) -> Emit {
        let this = cx.entity().downgrade();
        Rc::new(move |ev, window, cx| {
            let _ = this.update(cx, |shell, cx| shell.modal_event(ev, window, cx));
        })
    }

    /// Playlists où l'on peut ajouter un titre (partagées et locales).
    pub(super) fn playlist_choices(&self) -> Vec<(usize, PlaylistChoice)> {
        self.playlists
            .iter()
            .enumerate()
            .filter(|(_, p)| p.kind != PlaylistKind::Imported)
            .map(|(i, p)| {
                let meta = match p.kind {
                    PlaylistKind::Local => t!("atp-meta-local", tracks = p.track_count),
                    _ => t!(
                        "atp-meta-shared",
                        tracks = p.track_count,
                        members = p.members.len()
                    ),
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

    fn palette_matches(&self, cx: &App) -> Vec<(usize, PlaylistChoice)> {
        let q = self.inputs.palette.read(cx).value().to_lowercase();
        self.playlist_choices()
            .into_iter()
            .filter(|(_, p)| !q.is_empty() && p.title.to_lowercase().contains(&q))
            .take(5)
            .collect()
    }

    pub(super) fn modal_event(&mut self, ev: Event, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.modal.clone() else {
            return;
        };
        if ev == Event::Close {
            self.close_overlays(window, cx);
            return;
        }
        match (modal, ev) {
            (Modal::NewPlaylist { shared, .. }, Event::Pick(i)) => {
                self.modal = Some(Modal::NewPlaylist { color: i, shared });
            }
            (Modal::NewPlaylist { color, .. }, Event::Set(shared)) => {
                self.modal = Some(Modal::NewPlaylist { color, shared });
            }
            (Modal::NewPlaylist { color, shared }, Event::Confirm) => {
                let name = self.inputs.new_playlist.read(cx).value().trim().to_owned();
                if !name.is_empty() {
                    self.create_playlist(name, color, shared, cx);
                    self.close_overlays(window, cx);
                }
            }
            (Modal::AddToPlaylist { track, mut checked }, Event::Toggle(i)) => {
                if let Some(b) = checked.get_mut(i) {
                    *b = !*b;
                }
                self.modal = Some(Modal::AddToPlaylist { track, checked });
            }
            (Modal::AddToPlaylist { .. }, Event::Secondary) => {
                self.open_modal(
                    Modal::NewPlaylist {
                        color: 3,
                        shared: true,
                    },
                    window,
                    cx,
                );
            }
            (Modal::AddToPlaylist { checked, .. }, Event::Confirm) => {
                let choices = self.playlist_choices();
                for (k, (index, _)) in choices.iter().enumerate() {
                    if checked.get(k).copied().unwrap_or(false) {
                        self.playlists[*index].track_count += 1;
                    }
                }
                self.close_overlays(window, cx);
            }
            (Modal::Share { .. }, Event::Copy(link)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
            }
            (
                Modal::Share {
                    playlist,
                    mut removed,
                },
                Event::Remove(i),
            ) => {
                removed.push(i);
                self.modal = Some(Modal::Share { playlist, removed });
            }
            (Modal::Palette { .. }, Event::Pick(i)) => {
                self.modal = Some(Modal::Palette { selected: i });
                self.modal_event(Event::Confirm, window, cx);
            }
            (Modal::Palette { selected }, Event::Confirm) => {
                let matches = self.palette_matches(cx);
                let query = self.inputs.palette.read(cx).value().to_string();
                if let Some((index, _)) = matches.get(selected) {
                    let index = *index;
                    self.close_overlays(window, cx);
                    self.navigate(Screen::Playlist(index), cx);
                } else if selected == matches.len() {
                    self.open_modal(
                        Modal::NewPlaylist {
                            color: 0,
                            shared: true,
                        },
                        window,
                        cx,
                    );
                    self.inputs
                        .new_playlist
                        .update(cx, |i, cx| i.set_value(query, window, cx));
                } else {
                    self.close_overlays(window, cx);
                    self.open_search(window, cx);
                    self.search
                        .input
                        .update(cx, |i, cx| i.set_value(query, window, cx));
                }
            }
            (Modal::Output, Event::Pick(i)) => self.output = i,
            (Modal::Output, Event::Set(on)) => self.normalize = on,
            (Modal::Delete { playlist, .. }, Event::Set(for_all)) => {
                self.modal = Some(Modal::Delete { playlist, for_all });
            }
            (Modal::Delete { playlist, .. }, Event::Confirm) => {
                if playlist < self.playlists.len() {
                    self.playlists.remove(playlist);
                    self.pinned = self
                        .pinned
                        .iter()
                        .filter(|&&p| p != playlist)
                        .map(|&p| if p > playlist { p - 1 } else { p })
                        .collect();
                }
                self.close_overlays(window, cx);
                self.navigate(Screen::Library, cx);
            }
            (Modal::Replace { row, .. }, Event::Set(remember)) => {
                self.modal = Some(Modal::Replace { row, remember });
            }
            (Modal::Replace { row, remember }, Event::Confirm) => {
                if let Some(r) = self.playlist_rows.get_mut(row) {
                    r.state = RowState::Normal;
                    r.provider = ProviderId::YtMusic;
                }
                let _ = remember;
                self.close_overlays(window, cx);
            }
            (Modal::Replace { .. }, Event::Secondary) => self.close_overlays(window, cx),
            (m @ (Modal::StartListen { .. } | Modal::InviteToPlaylist { .. }), ev) => {
                self.social_modal_event(m, ev, window, cx);
            }
            (m @ (Modal::ShareLink { .. } | Modal::JoinLink | Modal::EditShared { .. }), ev) => {
                self.sharing_modal_event(m, ev, window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn create_playlist(
        &mut self,
        name: String,
        color: usize,
        shared: bool,
        cx: &mut Context<Self>,
    ) {
        // Playlist partagée : un vrai document P2P (milestone 9).
        if shared {
            let _ = color;
            self.create_shared_playlist(&name, cx);
            return;
        }
        // Les playlists de démo ont des textes `'static` : le nom saisi vit
        // aussi longtemps que l'application, comme une vraie playlist.
        let title: &'static str = Box::leak(name.clone().into_boxed_str());
        let monogram: &'static str = Box::leak(dialogs::monogram(&name).into_boxed_str());
        let (kind, status, meta): (_, &'static str, &'static str) = if shared {
            (PlaylistKind::Shared, "Hors ligne", "0 piste")
        } else {
            (PlaylistKind::Local, "Locale", "0 piste · locale")
        };
        self.playlists.push(demo::DemoPlaylist {
            title,
            status,
            card_meta: meta,
            monogram,
            color: dialogs::SWATCHES[color % dialogs::SWATCHES.len()],
            kind,
            track_count: 0,
            minutes: 0,
            members: &["me"],
            online: 0,
            description: "",
        });
        let index = self.playlists.len() - 1;
        self.navigate(Screen::Playlist(index), cx);
    }

    /// Couche des dialogues : voile, puis le dialogue centré.
    pub(super) fn modal_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.modal.clone()?;
        let emit = self.emitter(cx);
        let dialog: AnyElement = match &modal {
            Modal::NewPlaylist { color, shared } => {
                dialogs::new_playlist(&self.inputs.new_playlist, *color, *shared, &emit, cx)
                    .into_any_element()
            }
            Modal::AddToPlaylist { track, checked } => {
                let choices: Vec<_> = self
                    .playlist_choices()
                    .into_iter()
                    .map(|(_, c)| c)
                    .collect();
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
            Modal::Share { playlist, removed } => {
                let p = self.playlists.get(*playlist)?;
                let members: Vec<dialogs::ShareMember> = p
                    .members
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !removed.contains(i))
                    .map(|(i, name)| {
                        let peer = demo::peer(name);
                        let peer = if *name == "me" {
                            Peer {
                                name: t!("share-you", name = peer.name.to_string()).into(),
                                ..peer
                            }
                        } else {
                            peer
                        };
                        let role = if i == 0 && *name == "me" {
                            t!("role-owner")
                        } else {
                            role_label(name)
                        };
                        (peer, role, *name != "me")
                    })
                    .collect();
                dialogs::share_playlist(
                    p.title,
                    &invite_link(p.monogram, *playlist),
                    &t!("share-expiry-7d"),
                    &t!("role-editor"),
                    &members,
                    &emit,
                    cx,
                )
                .into_any_element()
            }
            Modal::Palette { selected } => {
                let matches: Vec<_> = self
                    .palette_matches(cx)
                    .into_iter()
                    .map(|(_, c)| c)
                    .collect();
                dialogs::palette(&self.inputs.palette, &matches, *selected, &emit, cx)
                    .into_any_element()
            }
            Modal::Output => {
                dialogs::audio_output(&OUTPUTS, self.output, self.normalize, &emit, cx)
                    .into_any_element()
            }
            Modal::Delete { playlist, for_all } => {
                let p = self.playlists.get(*playlist)?;
                let others = p.members.iter().filter(|m| **m != "me").count();
                dialogs::delete_playlist(p.title, others, *for_all, &emit, cx).into_any_element()
            }
            Modal::Replace { row, remember } => {
                let r = self.playlist_rows.get(*row)?;
                let duration = mixtape_ui::components::format_duration(r.duration_ms);
                let candidate = mixtape_ui::components::format_duration(r.duration_ms + 1000);
                let original = dialogs::Version {
                    provider: r.provider,
                    note: t!("replace-premium"),
                    title: r.title.to_owned(),
                    artist: r.artist.to_owned(),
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
            Modal::ShareLink { .. } | Modal::JoinLink | Modal::EditShared { .. } => {
                self.sharing_dialog(&modal, &emit, cx)?
            }
        };
        let width = match modal {
            Modal::Palette { .. } => 560.0,
            Modal::Output | Modal::Delete { .. } => 520.0,
            _ => 580.0,
        };
        let top = matches!(modal, Modal::Palette { .. });
        let _ = window;
        Some(
            div()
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
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_overlays(window, cx)),
                )
                .capture_key_down(
                    cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        this.modal_key(ev, window, cx)
                    }),
                )
                .child(
                    div()
                        .w(px(width))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(dialog),
                )
                .into_any_element(),
        )
    }

    fn modal_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.close_overlays(window, cx);
            }
            key @ ("up" | "down") => {
                if let Some(Modal::Palette { selected }) = self.modal.clone() {
                    cx.stop_propagation();
                    let total = self.palette_matches(cx).len() + 2;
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

    pub(super) fn open_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        corner: Anchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = Some(MenuState {
            target,
            position,
            corner,
            submenu: None,
            focused: None,
        });
        self.inputs
            .picker
            .update(cx, |i, cx| i.set_value("", window, cx));
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    fn menu_specs(&self, target: MenuTarget) -> Vec<Spec> {
        use MenuAction::*;
        let can_edit = true; // Vous êtes propriétaire des playlists de démo.
        match target {
            MenuTarget::PlaylistRow(row) => {
                let Some(r) = self.playlist_rows.get(row) else {
                    return Vec::new();
                };
                if matches!(r.state, RowState::NeedsPremium { .. }) && !self.spotify.can_stream() {
                    let adder = if r.added_by == "me" {
                        t!("you")
                    } else {
                        r.added_by.to_owned()
                    };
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
                        item(
                            IconName::Search,
                            t!("menu-find-equivalent"),
                            SearchEquivalent,
                        ),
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
                    item(
                        IconName::Plus,
                        t!("menu-add-playlist"),
                        Open(Submenu::Playlists),
                    ),
                ];
                if r.provider == ProviderId::Spotify {
                    v.push(
                        item(IconName::Heart, t!("menu-save-spotify"), SaveSpotify)
                            .detail(t!("menu-save-spotify-detail")),
                    );
                }
                v.extend([
                    Spec::Separator,
                    item(
                        IconName::External,
                        t!("menu-listen-on"),
                        Open(Submenu::Services),
                    ),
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
                    item(
                        IconName::Plus,
                        t!("menu-add-playlist"),
                        Open(Submenu::Playlists),
                    ),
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
            MenuTarget::QueueRow(_) => vec![
                item(IconName::Play, t!("menu-play-now"), PlayNow).shortcut(t!("key-enter")),
                item(IconName::ArrowUp, t!("menu-move-first"), MoveFirst)
                    .shortcut(t!("key-alt-up")),
                item(IconName::ArrowDown, t!("menu-move-last"), MoveLast)
                    .shortcut(t!("key-alt-down")),
                Spec::Separator,
                item(
                    IconName::Plus,
                    t!("menu-add-playlist"),
                    Open(Submenu::Playlists),
                ),
                Spec::Separator,
                item(IconName::Close, t!("menu-remove-queue"), Remove)
                    .shortcut(t!("key-delete"))
                    .danger(),
            ],
            MenuTarget::Playlist(index) => {
                let Some(p) = self.playlists.get(index) else {
                    return Vec::new();
                };
                let owner = p.members.first() == Some(&"me");
                let online: Vec<&str> = p
                    .members
                    .iter()
                    .copied()
                    .filter(|m| *m != "me")
                    .take(p.online as usize)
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
                    if p.kind == PlaylistKind::Shared {
                        v.push(item(IconName::UserPlus, t!("menu-invite"), Invite));
                        v.push(item(IconName::Link, t!("menu-copy-invite"), CopyInvite));
                    }
                } else {
                    v.push(item(IconName::Users, t!("menu-members"), ViewMembers));
                    v.push(
                        item(IconName::Link, t!("menu-copy-invite"), CopyInvite)
                            .detail(t!("menu-owner-only"))
                            .disabled(true),
                    );
                }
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
                let Some(m) = demo::members().into_iter().nth(index) else {
                    return Vec::new();
                };
                let peer = demo::peer(m.name);
                let name = peer.name.to_string();
                let online = matches!(m.link, Some(demo::PeerLink::Direct | demo::PeerLink::Relay));
                let status = if online {
                    t!("friend-online-on", service = "Spotify")
                } else {
                    t!("presence-offline")
                };
                vec![
                    Spec::Identity(peer.online(online), status),
                    item(IconName::User, t!("menu-profile"), ViewProfile),
                    item(
                        IconName::Sync,
                        t!("menu-listen-with", name = name.clone()),
                        SyncListen,
                    )
                    .detail(t!("menu-listen-with-detail", playlist = "Mock 1"))
                    .disabled(!online),
                    item(IconName::Mail, t!("menu-send-playlist"), SendPlaylist),
                    item(
                        IconName::Plus,
                        t!("menu-invite-to"),
                        Open(Submenu::Playlists),
                    ),
                    Spec::Separator,
                    item(IconName::Mute, t!("menu-mute"), Mute),
                    Spec::Separator,
                    item(IconName::Close, t!("menu-unfriend"), Unfriend).danger(),
                    item(IconName::Ban, t!("menu-block"), Block).danger(),
                ]
            }
        }
    }

    fn submenu_specs(&self, sub: Submenu) -> Vec<Spec> {
        use MenuAction::*;
        match sub {
            Submenu::Playlists => Vec::new(),
            Submenu::Services => [
                ProviderId::Spotify,
                ProviderId::YtMusic,
                ProviderId::SoundCloud,
            ]
            .into_iter()
            .map(|p| item(IconName::External, super::provider_label(p), PlayOn(p)))
            .collect(),
            Submenu::Share => {
                let mut v = vec![item(IconName::Link, t!("menu-copy-link"), CopyLink)];
                v.push(Spec::Separator);
                v.extend(demo::peers().into_iter().enumerate().map(|(i, p)| {
                    item(
                        IconName::Mail,
                        t!("menu-send-to", name = p.peer.name.to_string()),
                        SendTo(i),
                    )
                }));
                v
            }
        }
    }

    fn actions_of(specs: &[Spec]) -> Vec<(MenuAction, bool, String)> {
        specs
            .iter()
            .filter_map(|s| match s {
                Spec::Item {
                    action,
                    disabled,
                    label,
                    ..
                } => Some((*action, *disabled, label.clone())),
                _ => None,
            })
            .collect()
    }

    fn menu_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.menu.clone() else {
            return;
        };
        // Le champ de recherche du sous-menu garde ses touches.
        if state.submenu == Some(Submenu::Playlists)
            && self
                .inputs
                .picker
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
            && ev.keystroke.key != "escape"
        {
            return;
        }
        let actions = Self::actions_of(&self.menu_specs(state.target));
        let enabled: Vec<usize> = (0..actions.len()).filter(|&i| !actions[i].1).collect();
        let key = ev.keystroke.key.as_str();
        let step = |dir: isize| -> Option<usize> {
            let pos = state
                .focused
                .and_then(|f| enabled.iter().position(|&i| i == f));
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
                if let Some(f) = menu.focused {
                    let action = actions[f].0;
                    if key == "enter" || matches!(action, MenuAction::Open(_)) {
                        self.run_menu(action, window, cx);
                    }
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

    fn row_title(&self, row: usize) -> String {
        self.playlist_rows
            .get(row)
            .map(|r| format!("{} · {}", r.title, r.artist))
            .unwrap_or_default()
    }

    pub(super) fn run_menu(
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
            (MenuTarget::QueueRow(i), MoveFirst) => {
                let to = self.queue.current_index().map_or(0, |c| c + 1);
                self.move_in_queue(i, to.min(self.queue.len().saturating_sub(1)), cx)
            }
            (MenuTarget::QueueRow(i), MoveLast) => {
                self.move_in_queue(i, self.queue.len().saturating_sub(1), cx)
            }
            (MenuTarget::QueueRow(i), Remove) => self.remove_from_queue(i, cx),
            (MenuTarget::PlaylistRow(row), Remove) => {
                if row < self.playlist_rows.len() {
                    self.playlist_rows.remove(row);
                }
                self.selected_rows.clear();
            }
            (MenuTarget::Selection, Remove) => {
                let mut rows: Vec<usize> = self.selected_rows.iter().copied().collect();
                rows.sort_unstable_by(|a, b| b.cmp(a));
                for r in rows {
                    if r < self.playlist_rows.len() {
                        self.playlist_rows.remove(r);
                    }
                }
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
                        self.playlist_rows.swap(*r, to);
                    }
                    self.selected_rows = rows
                        .iter()
                        .map(|r| if up { r - 1 } else { r + 1 })
                        .collect();
                }
            }
            (MenuTarget::PlaylistRow(row), CopyLink) => {
                let title = self.playlist_rows.get(row).map(|r| r.title).unwrap_or("");
                cx.write_to_clipboard(ClipboardItem::new_string(track_link(title)));
            }
            (MenuTarget::PlaylistRow(row), SearchEquivalent | PlayOn(_)) => {
                self.open_modal(
                    Modal::Replace {
                        row,
                        remember: true,
                    },
                    window,
                    cx,
                );
            }
            (MenuTarget::PlaylistRow(row), ViewArtist) => {
                let artist = self.playlist_rows.get(row).map(|r| r.artist).unwrap_or("");
                self.open_search(window, cx);
                self.search
                    .input
                    .update(cx, |i, cx| i.set_value(artist, window, cx));
            }
            (target, AddTo(index)) => {
                if let Some(p) = self.playlists.get_mut(index) {
                    p.track_count += match target {
                        MenuTarget::Selection => self.selected_rows.len() as u32,
                        _ => 1,
                    };
                }
            }
            (
                MenuTarget::PlaylistRow(_) | MenuTarget::Selection | MenuTarget::QueueRow(_),
                NewPlaylist,
            ) => {
                self.open_modal(
                    Modal::NewPlaylist {
                        color: 3,
                        shared: true,
                    },
                    window,
                    cx,
                );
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
                    _ => t!("menu-selected", count = self.selected_rows.len()),
                };
                self.add_to_playlist_dialog(label, window, cx);
            }
            (MenuTarget::Playlist(i), Invite) => {
                self.open_modal(
                    Modal::Share {
                        playlist: i,
                        removed: Vec::new(),
                    },
                    window,
                    cx,
                );
            }
            (MenuTarget::Playlist(i), CopyInvite) => {
                if let Some(p) = self.playlists.get(i) {
                    cx.write_to_clipboard(ClipboardItem::new_string(invite_link(p.monogram, i)));
                }
            }
            (MenuTarget::Playlist(i), Pin) => {
                if !self.pinned.remove(&i) {
                    self.pinned.insert(i);
                }
            }
            (MenuTarget::Playlist(i), Delete) => {
                self.open_modal(
                    Modal::Delete {
                        playlist: i,
                        for_all: true,
                    },
                    window,
                    cx,
                );
            }
            (MenuTarget::Playlist(i), Leave) => {
                self.open_modal(
                    Modal::Delete {
                        playlist: i,
                        for_all: false,
                    },
                    window,
                    cx,
                );
            }
            (MenuTarget::Playlist(_) | MenuTarget::Friend(_), SyncListen) => {
                self.open_start_listen(None, None, window, cx);
            }
            (MenuTarget::Playlist(i), Play | ViewMembers | EditDetails) => {
                self.navigate(Screen::Playlist(i), cx);
            }
            (MenuTarget::Playlist(_), Shuffle) => self.toggle_shuffle(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Rend le menu ouvert (et son sous-menu), ancré au curseur ou au bouton.
    pub(super) fn menu_layer(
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
                            .child(
                                Avatar::new(Peer {
                                    online: None,
                                    ..peer
                                })
                                .diameter(30.0),
                            )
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
        let sub = state.submenu.map(|s| self.submenu_panel(s, cx));
        let panel = div()
            .flex()
            .items_start()
            .gap(px(4.0))
            .child(menu)
            .children(sub.map(|s| div().mt(px((sub_offset - 6.0).max(0.0))).child(s)));
        Some(
            deferred(
                anchored()
                    .position(state.position)
                    .anchor(state.corner)
                    .snap_to_window_with_margin(px(8.0))
                    .child(
                        div()
                            .id("menu-layer")
                            .occlude()
                            .track_focus(&self.overlay_focus)
                            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                                this.menu_key(ev, window, cx)
                            }))
                            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                this.menu = None;
                                cx.notify();
                            }))
                            .child(panel),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// Sous-menu : choix d'une playlist (avec recherche) ou liste simple.
    fn submenu_panel(&self, sub: Submenu, cx: &mut Context<Self>) -> AnyElement {
        if sub != Submenu::Playlists {
            let mut menu = Menu::new("submenu").width(230.0);
            for (i, spec) in self.submenu_specs(sub).into_iter().enumerate() {
                menu = match spec {
                    Spec::Item {
                        icon,
                        label,
                        action,
                        ..
                    } => menu.item(
                        MenuItem::new(("submenu-item", i), label)
                            .icon(icon)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_menu(action, window, cx)
                            })),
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
            .child(
                div()
                    .my(px(3.0))
                    .mx(px(6.0))
                    .h(px(1.0))
                    .bg(c.text_primary.alpha(0.08)),
            )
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

    pub(super) fn add_to_playlist_dialog(
        &mut self,
        track: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = self.playlist_choices().len();
        let mut checked = vec![false; n];
        if let Some(first) = checked.first_mut() {
            *first = true;
        }
        self.open_modal(Modal::AddToPlaylist { track, checked }, window, cx);
    }
}

/// Rôle d'un membre de démo, accordé (« Éditrice », « Lecteur »).
pub(super) fn role_label(name: &str) -> String {
    demo::members()
        .into_iter()
        .find(|m| m.name == name)
        .map_or_else(
            || t!("role-editor"),
            |m| match (m.role, m.feminine) {
                (demo::Role::Owner, _) => t!("role-owner"),
                (demo::Role::Editor, true) => t!("role-editor-f"),
                (demo::Role::Editor, false) => t!("role-editor"),
                (demo::Role::Reader, true) => t!("role-reader-f"),
                (demo::Role::Reader, false) => t!("role-reader"),
            },
        )
}

#[cfg(test)]
mod tests {
    use super::{invite_link, track_link};

    #[test]
    fn links() {
        let link = invite_link("RD", 0);
        assert!(link.starts_with("mixtape://join/rd-"), "{link}");
        assert_eq!(link.len(), "mixtape://join/rd-".len() + 6);
        assert_eq!(invite_link("RD", 0), link, "stable");
        assert_eq!(
            track_link("Lumière de verre"),
            "mixtape://track/lumière-de-verre"
        );
    }
}
