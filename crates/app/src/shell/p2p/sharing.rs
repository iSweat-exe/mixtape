//! Peer-to-peer playlist sharing in the app (milestone 9).
//!
//! - the iroh node runs in [`mixtape_p2p::Service`], started in the background;
//! - the UI reads a snapshot (`playlists`, `diag`), re-read when the node
//!   signals a change;
//! - screens: Shared playlist, Conflicts, and Settings › Network (relay and
//!   directory addresses, network diagnostics);
//! - dialogs: Create (from "New playlist"), Edit, Invite (link to copy), Join
//!   (pasted link or one opened from the system).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mixtape_p2p::{
    Activity, DnsChoice, Invite, LinkKind, NetDiagnostics, PlaylistId, PlaylistView, PublicKey,
    RejectReason, RelayChoice, Role, Service, Version,
};
use mixtape_ui::components::{
    Avatar, Badge, Banner, Button, ButtonSize, ButtonVariant, Cover, DialogFrame, EmptyState,
    IconButton, Switch, TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla};

use crate::dialogs::{Emit, Event};
use crate::shell::overlay::Modal;
use crate::shell::widgets::{
    ago, card, field_label, heading, kv, mono, note, peer_for, person, playlist_banner,
    playlist_cover, role_name, short,
};
use crate::shell::{AppShell, Screen};

const INVITE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Debug, Clone, PartialEq)]
pub enum ServiceState {
    Starting,
    Ready,
    Failed(String),
}

/// Costly node results (each call replays the playlist's Loro history), kept
/// until the next sharing refresh.
#[derive(Default)]
struct Memo {
    activity: HashMap<PlaylistId, Rc<Vec<Activity>>>,
    versions: HashMap<PlaylistId, Rc<Vec<Version>>>,
}

pub struct Sharing {
    service: Option<Arc<Service>>,
    memo: RefCell<Memo>,
    state: ServiceState,
    playlists: Vec<PlaylistView>,
    diag: Option<NetDiagnostics>,
    /// Result of the last action: (success, message).
    pub(in crate::shell) message: Option<(bool, String)>,
    busy: bool,
    generation: u64,
    ticks: u32,
    /// Link received at launch (`mixtape mixtape://join/…`), opened as soon as the node is ready.
    pending_link: Option<String>,
    /// Link to offer in the Join dialog while its field is empty.
    queued_link: Option<String>,
    /// Imported playlists whose cover has already been attempted.
    covers_tried: std::collections::HashSet<PlaylistId>,
    /// Friends already invited from the open Invite dialog.
    invited: std::collections::HashSet<PublicKey>,
    relay: Entity<InputState>,
    dns: Entity<InputState>,
    pseudo: Entity<InputState>,
    join: Entity<InputState>,
    title: Entity<InputState>,
    description: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl Sharing {
    pub fn new(
        settings: &crate::settings::NetworkSettings,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let relay_value = settings.relay.to_input();
        let dns_value = settings.dns.to_input();
        let pseudo_value = settings.pseudo.clone();
        let relay = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("net-relay-default"))
                .default_value(relay_value)
        });
        let dns = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(mixtape_p2p::config::N0_DNS)
                .default_value(dns_value)
        });
        let pseudo = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("net-pseudo-placeholder"))
                .default_value(pseudo_value)
        });
        let join = cx.new(|cx| InputState::new(window, cx).placeholder("mixtape://join/…"));
        let title = cx.new(|cx| InputState::new(window, cx));
        let description = cx.new(|cx| InputState::new(window, cx));
        // The invite preview follows what is typed in the link field.
        let sub = cx.subscribe_in(&join, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            service: None,
            memo: RefCell::default(),
            state: ServiceState::Starting,
            playlists: Vec::new(),
            diag: None,
            message: None,
            busy: false,
            generation: 0,
            ticks: 0,
            pending_link: None,
            queued_link: None,
            covers_tried: Default::default(),
            invited: Default::default(),
            relay,
            dns,
            pseudo,
            join,
            title,
            description,
            _subscriptions: vec![sub],
        }
    }

    pub fn playlists(&self) -> &[PlaylistView] {
        &self.playlists
    }

    pub(in crate::shell) fn view(
        &self,
        id: &PlaylistId,
    ) -> Option<&PlaylistView> {
        self.playlists.iter().find(|p| &p.id == id)
    }

    fn me(&self) -> Option<PublicKey> {
        self.diag.as_ref().map(|d| d.user)
    }

    pub(in crate::shell) fn edit_inputs(&self) -> (&Entity<InputState>, &Entity<InputState>) {
        (&self.title, &self.description)
    }

    pub(in crate::shell) fn pseudo_input(&self) -> &Entity<InputState> {
        &self.pseudo
    }

    pub(in crate::shell) fn me_key(&self) -> Option<PublicKey> {
        self.me()
    }

    pub(in crate::shell) fn diag_ref(&self) -> Option<&NetDiagnostics> {
        self.diag.as_ref()
    }

    pub(in crate::shell) fn service_handle(&self) -> Option<Arc<Service>> {
        self.service.clone()
    }

    /// A playlist's activity feed, computed once between two refreshes.
    pub(in crate::shell) fn activity_of(
        &self,
        id: &PlaylistId,
    ) -> Rc<Vec<Activity>> {
        if let Some(hit) = self.memo.borrow().activity.get(id) {
            return Rc::clone(hit);
        }
        // No service yet (not ready): nothing to cache.
        let Some(service) = &self.service else {
            return Rc::default();
        };
        let fresh = Rc::new(service.node().activity(id));
        self.memo.borrow_mut().activity.insert(*id, Rc::clone(&fresh));
        fresh
    }

    /// A playlist's history versions, computed once between two refreshes.
    pub(in crate::shell) fn versions_of(
        &self,
        id: &PlaylistId,
    ) -> Rc<Vec<Version>> {
        if let Some(hit) = self.memo.borrow().versions.get(id) {
            return Rc::clone(hit);
        }
        // No service yet (not ready): nothing to cache.
        let Some(service) = &self.service else {
            return Rc::default();
        };
        let fresh = Rc::new(service.node().versions(id));
        self.memo.borrow_mut().versions.insert(*id, Rc::clone(&fresh));
        fresh
    }
}

fn link_badge(link: LinkKind) -> Badge {
    match link {
        LinkKind::Direct => Badge::new(t!("peer-direct")).tone(Tone::Success).dot(),
        LinkKind::Relay => Badge::new(t!("peer-relay")).tone(Tone::Warning).dot(),
        LinkKind::Connecting => Badge::new(t!("net-connecting")).tone(Tone::Info).dot(),
        LinkKind::Offline => Badge::new(t!("net-peer-offline")),
    }
}

fn reason_text(r: RejectReason) -> String {
    match r {
        RejectReason::NotMember => t!("conflict-not-member"),
        RejectReason::ReadOnly => t!("conflict-read-only"),
        RejectReason::Revoked => t!("conflict-revoked"),
        RejectReason::MissingDependencies => t!("conflict-missing"),
    }
}

fn error_text(e: &mixtape_p2p::Error) -> String {
    match e {
        mixtape_p2p::Error::InviteExpired => t!("join-expired"),
        mixtape_p2p::Error::BadInvite(_) | mixtape_p2p::Error::BadSignature => t!("join-invalid"),
        mixtape_p2p::Error::Forbidden(_) => t!("share-forbidden", error = e.to_string()),
        _ => t!("share-error", error = e.to_string()),
    }
}

impl AppShell {
    /// (Re)starts the node with the current network settings.
    pub(in crate::shell) fn start_sharing(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.sharing.generation += 1;
        let generation = self.sharing.generation;
        self.sharing.state = ServiceState::Starting;
        self.sharing.diag = None;
        // Stopping the old node closes its connections: keep it off the UI thread.
        if let Some(old) = self.sharing.service.take() {
            cx.background_executor().spawn(async move { drop(old) }).detach();
        }
        let config = self.settings.network.config();
        let pseudo = self.settings.network.pseudo();
        let offline = self.settings.network.offline;
        let task = cx.background_executor().spawn(async move {
            let service = Service::start(config, pseudo)?;
            if offline {
                service.block_on(service.node().set_online(false));
            }
            Ok::<_, mixtape_p2p::Error>(Arc::new(service))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.sharing.generation != generation {
                    return;
                }
                match result {
                    Ok(service) => {
                        // My photo goes out with presence; my key displays it everywhere.
                        service.node().set_avatar(crate::avatars::load_mine());
                        crate::avatars::set_my_key(&service.node().identity().user());
                        shell.sharing.service = Some(service);
                        shell.sharing.state = ServiceState::Ready;
                        shell.refresh_sharing();
                        if let Some(link) = shell.sharing.pending_link.take() {
                            shell.join_link_on_ready(link, cx);
                        }
                    }
                    Err(e) => shell.sharing.state = ServiceState::Failed(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Picks a profile photo, saves it and sends it to friends.
    fn pick_avatar(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("profile-photo-pick").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            // Decoding and downscaling off the UI thread.
            let result = cx
                .background_executor()
                .spawn(async move { crate::avatars::set_mine(&path) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(bytes) => {
                        if let Some(s) = shell.sharing.service_handle() {
                            s.node().set_avatar(Some(bytes));
                            crate::avatars::set_my_key(&s.node().identity().user());
                        }
                        shell.sharing.message = Some((true, t!("profile-photo-saved")));
                    }
                    Err(e) => {
                        shell.sharing.message =
                            Some((false, t!("profile-photo-failed", error = e)));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_avatar(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        crate::avatars::remove_mine();
        if let Some(s) = self.sharing.service_handle() {
            s.node().set_avatar(None);
            crate::avatars::set_my_key(&s.node().identity().user());
        }
        cx.notify();
    }

    /// Invitation link passed as a launch argument.
    pub fn open_invite_link(
        &mut self,
        link: String,
        cx: &mut Context<Self>,
    ) {
        if self.sharing.state == ServiceState::Ready {
            self.join_link_on_ready(link, cx);
        } else {
            self.sharing.pending_link = Some(link);
        }
    }

    pub(in crate::shell) fn refresh_sharing(&mut self) {
        // History may have changed: cached results are stale.
        *self.sharing.memo.get_mut() = Memo::default();
        if let Some(service) = &self.sharing.service {
            self.sharing.playlists = service.node().playlists();
            self.sharing.diag = Some(service.node().diagnostics());
        }
        self.rebuild_collections();
    }

    /// Called on every UI tick (200 ms).
    pub(in crate::shell) fn sharing_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.sharing.service.clone() else {
            return;
        };
        self.sharing.ticks = self.sharing.ticks.wrapping_add(1);
        // Diagnostics (RTT, paths) change without events: re-read every 2 s.
        let periodic = self.sharing.ticks.is_multiple_of(10)
            && self.screen == Screen::Settings
            && self.settings_tab == crate::shell::settings_page::SettingsTab::Network;
        let dirty = service.take_dirty();
        if dirty || periodic {
            self.refresh_sharing();
            self.backfill_covers(cx);
            cx.notify();
        }
        self.social_tick(dirty, cx);
        // Update: check again every 6 h; progress is redrawn.
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(6 * 3600 * 5) {
            self.check_update(cx);
        }
        if matches!(self.polish.update, crate::shell::polish::UpdateState::Downloading(..)) {
            cx.notify();
        }
        // Interrupted import: matching resumes on its own.
        self.import_step(cx);
    }

    /// Imported playlist without a cover that I can edit: a mosaic of its first
    /// covers (one attempt per playlist and per launch).
    fn backfill_covers(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let todo: Vec<(PlaylistId, Vec<String>)> = self
            .sharing
            .playlists
            .iter()
            .filter(|p| {
                p.origin.is_some()
                    && p.settings.cover.is_none()
                    && p.my_role.is_some_and(Role::can_edit)
                    && !self.sharing.covers_tried.contains(&p.id)
            })
            .map(|p| {
                let urls =
                    p.tracks.iter().filter_map(|e| crate::artwork::url_of(&e.track)).collect();
                (p.id, urls)
            })
            .collect();
        for (id, urls) in todo {
            self.sharing.covers_tried.insert(id);
            self.set_mosaic_cover(id, urls, cx);
        }
    }

    fn service(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<Arc<Service>> {
        let s = self.sharing.service.clone();
        if s.is_none() {
            self.sharing.message = Some((false, t!("share-not-ready")));
            cx.notify();
        }
        s
    }

    fn report(
        &mut self,
        result: mixtape_p2p::Result<()>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => self.refresh_sharing(),
            Err(e) => self.sharing.message = Some((false, error_text(&e))),
        }
        cx.notify();
    }

    pub(in crate::shell) fn shared_edit(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mixtape_p2p::Node) -> mixtape_p2p::Result<()>,
    ) {
        let Some(service) = self.service(cx) else {
            return;
        };
        let result = f(service.node());
        self.report(result, cx);
    }

    /// Plays the shared playlist from track `start`.
    pub(in crate::shell) fn play_shared(
        &mut self,
        id: PlaylistId,
        start: usize,
        cx: &mut Context<Self>,
    ) {
        if !self.can_pick_tracks() {
            return;
        }
        let Some(view) = self.sharing.view(&id).cloned() else {
            return;
        };
        let mut ids = Vec::new();
        for entry in &view.tracks {
            let t = &entry.track;
            self.ensure_catalog(t);
            ids.push(t.id.clone());
        }
        self.play_collection(&ids, start, None, cx);
    }

    fn set_offline(
        &mut self,
        offline: bool,
        cx: &mut Context<Self>,
    ) {
        self.settings.network.offline = offline;
        self.persist_settings();
        let Some(service) = self.service(cx) else {
            return;
        };
        self.sharing.busy = true;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { service.block_on(service.node().set_online(!offline)) });
        cx.spawn(async move |this, cx| {
            task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.sharing.busy = false;
                shell.refresh_sharing();
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sharing_busy(&self) -> bool {
        self.sharing.busy
    }

    pub(in crate::shell) fn sync_now(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.service(cx) else {
            return;
        };
        self.sharing.busy = true;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { service.block_on(service.node().sync_now()) });
        cx.spawn(async move |this, cx| {
            task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.sharing.busy = false;
                shell.refresh_sharing();
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sharing_not_ready(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.sharing.message = Some((false, t!("share-not-ready")));
        cx.notify();
    }

    pub(in crate::shell) fn sharing_message_set(
        &mut self,
        ok: bool,
        text: String,
    ) {
        self.sharing.message = Some((ok, text));
    }

    pub(in crate::shell) fn join_shared(
        &mut self,
        link: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.service(cx) else {
            return;
        };
        self.sharing.busy = true;
        self.sharing.message = None;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { service.block_on(service.node().join(&link)) });
        let _ = window;
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.sharing.busy = false;
                match result {
                    Ok(id) => {
                        shell.layer.modal = None;
                        shell.sharing.queued_link = None;
                        shell.refresh_sharing();
                        shell.navigate(Screen::Shared(id), cx);
                    }
                    Err(e) => shell.sharing.message = Some((false, error_text(&e))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Settings › Network: saves relay, directory and pseudo, then restarts.
    fn apply_network(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let relay = self.sharing.relay.read(cx).value().to_string();
        let dns = self.sharing.dns.read(cx).value().to_string();
        let pseudo = self.sharing.pseudo.read(cx).value().trim().to_owned();
        let parsed = RelayChoice::parse(&relay).and_then(|r| Ok((r, DnsChoice::parse(&dns)?)));
        let (relay, dns) = match parsed {
            Ok(v) => v,
            Err(e) => {
                self.sharing.message = Some((false, t!("net-invalid", error = e.to_string())));
                cx.notify();
                return;
            }
        };
        self.settings.network.relay = relay;
        self.settings.network.dns = dns;
        self.settings.network.pseudo = pseudo;
        if let Err(e) = self.settings.save() {
            self.sharing.message = Some((false, t!("sc-save-failed", error = e)));
            cx.notify();
            return;
        }
        self.sharing.message = Some((true, t!("net-applied")));
        self.start_sharing(cx);
        cx.notify();
    }

    pub(in crate::shell) fn open_share_link(
        &mut self,
        id: PlaylistId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sharing.message = None;
        self.sharing.invited.clear();
        self.open_modal(
            Modal::ShareLink {
                id,
                role: Role::Editor,
                single_use: false,
                link: None,
                expiry: 1,
            },
            window,
            cx,
        );
        self.share_link(id, Role::Editor, false, 1, cx);
    }

    /// (Re)generates the invite dialog's link for these options.
    fn share_link(
        &mut self,
        id: PlaylistId,
        role: Role,
        single_use: bool,
        expiry: u8,
        cx: &mut Context<Self>,
    ) {
        let ttl = match expiry {
            0 => Duration::from_secs(24 * 3600),
            1 => INVITE_TTL,
            // "Never": ten years.
            _ => Duration::from_secs(10 * 365 * 24 * 3600),
        };
        let link = self
            .sharing
            .service
            .as_ref()
            .and_then(|s| s.node().invite(&id, role, ttl, single_use).ok());
        self.layer.modal = Some(Modal::ShareLink { id, role, single_use, link, expiry });
        cx.notify();
    }

    pub(in crate::shell) fn open_join(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sharing.message = None;
        self.open_modal(Modal::JoinLink, window, cx);
        self.sharing.join.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.focus(window, cx)
        });
    }

    pub(in crate::shell) fn sharing_message(&self) -> Option<Banner> {
        self.sharing
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text))
    }

    pub(in crate::shell) fn sharing_status_banner(&self) -> Option<Banner> {
        match &self.sharing.state {
            ServiceState::Starting => Some(Banner::new(Tone::Info, t!("share-starting"))),
            ServiceState::Failed(e) => {
                Some(Banner::new(Tone::Danger, t!("share-failed-title")).description(e.clone()))
            }
            ServiceState::Ready => None,
        }
    }
}

impl AppShell {
    /// Opens the Join dialog with a link received from the system.
    fn join_link_on_ready(
        &mut self,
        link: String,
        cx: &mut Context<Self>,
    ) {
        if link.starts_with(mixtape_p2p::listen::LISTEN_SCHEME) {
            if let Ok(invite) = mixtape_p2p::ListenInvite::parse(&link) {
                self.join_listening(invite, cx);
            }
            return;
        }
        self.sharing.queued_link = Some(link);
        self.sharing.message = None;
        self.layer.menu = None;
        self.layer.modal = Some(Modal::JoinLink);
        cx.notify();
    }

    /// Link for the Join dialog: what was typed, otherwise the link received from the system.
    fn join_text(
        &self,
        cx: &App,
    ) -> String {
        let typed = self.sharing.join.read(cx).value().trim().to_owned();
        if typed.is_empty() { self.sharing.queued_link.clone().unwrap_or_default() } else { typed }
    }
}

fn opt(el: Option<Banner>) -> AnyElement {
    match el {
        Some(b) => b.into_any_element(),
        None => div().into_any_element(),
    }
}

use mixtape_core::now_ms;

mod dialog;
mod network_tab;

/// `true` if the command-line argument is an invitation link.
pub fn is_invite_link(arg: &str) -> bool {
    arg.starts_with(mixtape_p2p::invite::SCHEME)
        || arg.starts_with(mixtape_p2p::listen::LISTEN_SCHEME)
}
