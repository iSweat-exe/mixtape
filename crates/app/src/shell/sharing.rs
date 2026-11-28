//! Partage P2P des playlists dans l'application (milestone 9).
//!
//! - le nœud iroh tourne dans [`mixtape_sync::Service`], démarré en arrière-plan ;
//! - l'interface lit un instantané (`playlists`, `diag`), relu quand le nœud
//!   signale un changement ;
//! - écrans : Playlist partagée, Conflits, et Réglages › Réseau (adresses de
//!   relais et d'annuaire, diagnostic réseau) ;
//! - dialogues : Création (dans « Nouvelle playlist »), Édition, Invitation
//!   (lien à copier), Rejoindre (lien collé ou ouvert depuis le système).

use std::sync::Arc;
use std::time::Duration;

use mixtape_core::{TrackMeta, TrackRef};
use mixtape_sync::{
    DnsChoice, Invite, LinkKind, NetDiagnostics, PlaylistId, PlaylistView, PublicKey,
    RejectReason, RelayChoice, Role, Service,
};
use mixtape_theme::Color;
use mixtape_ui::components::{
    Avatar, Badge, Banner, Button, ButtonSize, ButtonVariant, Cover, DialogFrame, EmptyState,
    IconButton, Peer, Switch, TextField, Tone, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla, icons};

use super::overlay::Modal;
use super::search::RemoteTrack;
use super::{AppShell, Screen};
use crate::dialogs::{Emit, Event};

/// Durée de validité d'un lien d'invitation.
const INVITE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Debug, Clone, PartialEq)]
pub enum ServiceState {
    Starting,
    Ready,
    Failed(String),
}

pub struct Sharing {
    service: Option<Arc<Service>>,
    state: ServiceState,
    playlists: Vec<PlaylistView>,
    diag: Option<NetDiagnostics>,
    /// Résultat de la dernière action : (réussie, message).
    message: Option<(bool, String)>,
    busy: bool,
    generation: u64,
    ticks: u32,
    /// Lien reçu au lancement (`mixtape mixtape://join/…`), ouvert dès que le nœud est prêt.
    pending_link: Option<String>,
    /// Lien à proposer dans le dialogue Rejoindre tant que le champ est vide.
    queued_link: Option<String>,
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
                .placeholder(mixtape_sync::config::N0_DNS)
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
        // L'aperçu de l'invitation suit la saisie du lien.
        let sub = cx.subscribe_in(&join, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            service: None,
            state: ServiceState::Starting,
            playlists: Vec::new(),
            diag: None,
            message: None,
            busy: false,
            generation: 0,
            ticks: 0,
            pending_link: None,
            queued_link: None,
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

    fn view(&self, id: &PlaylistId) -> Option<&PlaylistView> {
        self.playlists.iter().find(|p| &p.id == id)
    }

    fn me(&self) -> Option<PublicKey> {
        self.diag.as_ref().map(|d| d.user)
    }

    pub(super) fn service_handle(&self) -> Option<Arc<Service>> {
        self.service.clone()
    }
}

// ── Petits outils d'affichage ─────────────────────────────────────────────

/// Monogramme et couleur stables d'une playlist partagée.
pub fn playlist_cover(p: &PlaylistView) -> (String, Color) {
    super::ytmusic::placeholder(&p.title, &p.id.to_string())
}

pub(super) fn role_name(role: Role) -> String {
    match role {
        Role::Owner => t!("role-owner"),
        Role::Editor => t!("role-editor"),
        Role::Reader => t!("role-reader"),
    }
}

fn short(key: &PublicKey) -> String {
    key.fmt_short().to_string()
}

pub(super) fn person(pseudo: Option<&str>, key: &PublicKey) -> String {
    pseudo.map(str::to_owned).unwrap_or_else(|| short(key))
}

pub(super) fn peer_for(name: &str, key: &PublicKey, online: Option<bool>) -> Peer {
    let (_, color) = super::ytmusic::placeholder(name, &key.to_z32());
    let peer = Peer::new(name.to_owned(), color);
    match online {
        Some(on) => peer.online(on),
        None => peer,
    }
}

pub(super) fn ago(ms: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let s = now.saturating_sub(ms) / 1000;
    match s {
        0..=59 => t!("sync-ago-now"),
        60..=3599 => t!("sync-ago-min", n = s / 60),
        _ => t!("sync-ago-h", n = s / 3600),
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

fn error_text(e: &mixtape_sync::Error) -> String {
    match e {
        mixtape_sync::Error::InviteExpired => t!("join-expired"),
        mixtape_sync::Error::BadInvite(_) | mixtape_sync::Error::BadSignature => t!("join-invalid"),
        mixtape_sync::Error::Forbidden(_) => t!("share-forbidden", error = e.to_string()),
        _ => t!("share-error", error = e.to_string()),
    }
}

pub(super) fn card(cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.colors;
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(20.0))
        .rounded(px(theme.shape.radius_md))
        .bg(c.surface_raised.alpha(theme.background.glass))
        .border_1()
        .border_color(c.text_primary.alpha(0.06))
}

pub(super) fn heading(text: String) -> Div {
    div()
        .text_size(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn field_label(text: String, cx: &App) -> Div {
    div()
        .text_size(px(13.0))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

pub(super) fn note(text: String, cx: &App) -> Div {
    div()
        .text_size(px(12.0))
        .line_height(relative(1.45))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

fn mono(text: String, cx: &App) -> Div {
    div()
        .font_family(cx.theme().typography.font_mono.clone())
        .text_size(px(12.0))
        .child(text)
}

/// Ligne « libellé — valeur » du diagnostic.
fn kv(label: String, value: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .min_h(px(28.0))
        .child(field_label(label, cx).w(px(180.0)).flex_none())
        .child(div().flex().items_center().gap(px(8.0)).min_w_0().child(value))
}

impl AppShell {
    // ── Cycle de vie du service ───────────────────────────────────────────

    /// (Re)démarre le nœud avec les réglages réseau courants.
    pub(super) fn start_sharing(&mut self, cx: &mut Context<Self>) {
        self.sharing.generation += 1;
        let generation = self.sharing.generation;
        self.sharing.state = ServiceState::Starting;
        self.sharing.diag = None;
        // L'arrêt de l'ancien nœud ferme ses connexions : pas sur le fil de l'interface.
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
            Ok::<_, mixtape_sync::Error>(Arc::new(service))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.sharing.generation != generation {
                    return;
                }
                match result {
                    Ok(service) => {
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

    /// Lien d'invitation passé en argument au lancement.
    pub fn open_invite_link(&mut self, link: String, cx: &mut Context<Self>) {
        if self.sharing.state == ServiceState::Ready {
            self.join_link_on_ready(link, cx);
        } else {
            self.sharing.pending_link = Some(link);
        }
    }

    fn refresh_sharing(&mut self) {
        if let Some(service) = &self.sharing.service {
            self.sharing.playlists = service.node().playlists();
            self.sharing.diag = Some(service.node().diagnostics());
        }
    }

    /// Appelé à chaque battement de l'interface (200 ms).
    pub(super) fn sharing_tick(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.sharing.service.clone() else {
            return;
        };
        self.sharing.ticks = self.sharing.ticks.wrapping_add(1);
        // Le diagnostic (RTT, chemins) bouge sans événement : relu toutes les 2 s.
        let periodic = self.sharing.ticks.is_multiple_of(10)
            && self.screen == Screen::Settings
            && self.settings_tab == super::settings_page::SettingsTab::Network;
        let dirty = service.take_dirty();
        if dirty || periodic {
            self.refresh_sharing();
            cx.notify();
        }
        self.social_tick(dirty, cx);
    }

    fn service(&mut self, cx: &mut Context<Self>) -> Option<Arc<Service>> {
        let s = self.sharing.service.clone();
        if s.is_none() {
            self.sharing.message = Some((false, t!("share-not-ready")));
            cx.notify();
        }
        s
    }

    fn report(&mut self, result: mixtape_sync::Result<()>, cx: &mut Context<Self>) {
        match result {
            Ok(()) => self.refresh_sharing(),
            Err(e) => self.sharing.message = Some((false, error_text(&e))),
        }
        cx.notify();
    }

    // ── Actions ───────────────────────────────────────────────────────────

    /// Création : nouvelle playlist partagée, dont on est propriétaire.
    pub(super) fn create_shared_playlist(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(service) = self.service(cx) else { return };
        match service.node().create_playlist(name) {
            Ok(id) => {
                self.refresh_sharing();
                self.navigate(Screen::Shared(id), cx);
            }
            Err(e) => self.report(Err(e), cx),
        }
    }

    fn shared_edit(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mixtape_sync::Node) -> mixtape_sync::Result<()>,
    ) {
        let Some(service) = self.service(cx) else { return };
        let result = f(service.node());
        self.report(result, cx);
    }

    /// Piste en cours, avec ses métadonnées copiées dans le document.
    fn current_shareable(&self) -> Option<TrackRef> {
        let mut track = self.queue.current()?.clone();
        if !track.provider.is_shareable() {
            return None;
        }
        if let Some(r) = self.catalog.get(&track.id).filter(|r| r.provider == track.provider) {
            track.title = Some(r.title.clone());
            track.artist = Some(r.artist.clone());
            track.duration_ms = Some(r.duration_ms as u32);
            track.isrc = r.isrc.clone();
        }
        Some(track)
    }

    /// Lit la playlist partagée à partir de la piste `start`.
    fn play_shared(&mut self, id: PlaylistId, start: usize, cx: &mut Context<Self>) {
        let Some(view) = self.sharing.view(&id).cloned() else { return };
        let mut ids = Vec::new();
        for entry in &view.tracks {
            let t = &entry.track;
            if !self.catalog.contains_key(&t.id) {
                let meta = TrackMeta {
                    title: t.title.clone().unwrap_or_else(|| t.id.clone()),
                    artists: t.artist.clone().into_iter().collect(),
                    album: None,
                    duration_ms: t.duration_ms,
                    isrc: t.isrc.clone(),
                    artwork_url: None,
                };
                self.catalog.insert(t.id.clone(), RemoteTrack::from_meta(t, &meta));
            }
            ids.push(t.id.clone());
        }
        self.play_collection(&ids, start, None, cx);
    }

    fn set_offline(&mut self, offline: bool, cx: &mut Context<Self>) {
        self.settings.network.offline = offline;
        let _ = self.settings.save();
        let Some(service) = self.service(cx) else { return };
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

    fn sync_now(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.service(cx) else { return };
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

    fn join_shared(&mut self, link: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(service) = self.service(cx) else { return };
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
                        shell.modal = None;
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

    /// Réglages › Réseau : enregistre relais, annuaire et pseudo, puis redémarre.
    fn apply_network(&mut self, cx: &mut Context<Self>) {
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

    // ── Dialogues ─────────────────────────────────────────────────────────

    pub(super) fn open_share_link(&mut self, id: PlaylistId, window: &mut Window, cx: &mut Context<Self>) {
        self.sharing.message = None;
        self.open_modal(
            Modal::ShareLink { id, role: Role::Editor, single_use: false, link: None },
            window,
            cx,
        );
    }

    pub(super) fn open_join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sharing.message = None;
        self.open_modal(Modal::JoinLink, window, cx);
        self.sharing.join.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.focus(window, cx)
        });
    }

    fn open_edit(&mut self, id: PlaylistId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.sharing.view(&id).cloned() else { return };
        self.sharing.message = None;
        self.open_modal(Modal::EditShared { id }, window, cx);
        self.sharing.title.update(cx, |i, cx| {
            i.set_value(view.title.clone(), window, cx);
            i.focus(window, cx)
        });
        self.sharing
            .description
            .update(cx, |i, cx| i.set_value(view.description.clone(), window, cx));
    }

    /// Événements des dialogues du partage.
    pub(super) fn sharing_modal_event(
        &mut self,
        modal: Modal,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (modal, ev) {
            (Modal::ShareLink { id, single_use, .. }, Event::Pick(i)) => {
                let role = if i == 0 { Role::Editor } else { Role::Reader };
                self.modal = Some(Modal::ShareLink { id, role, single_use, link: None });
            }
            (Modal::ShareLink { id, role, .. }, Event::Set(single_use)) => {
                self.modal = Some(Modal::ShareLink { id, role, single_use, link: None });
            }
            (Modal::ShareLink { id, role, single_use, .. }, Event::Confirm) => {
                let Some(service) = self.service(cx) else { return };
                match service.node().invite(&id, role, INVITE_TTL, single_use) {
                    Ok(link) => self.modal = Some(Modal::ShareLink { id, role, single_use, link: Some(link) }),
                    Err(e) => self.sharing.message = Some((false, error_text(&e))),
                }
            }
            (Modal::ShareLink { .. }, Event::Copy(link)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
                self.sharing.message = Some((true, t!("share-copied")));
            }
            (Modal::ShareLink { id, .. }, Event::Remove(i)) => {
                let target = self.sharing.view(&id).and_then(|v| v.members.get(i)).map(|m| m.user);
                if let Some(user) = target {
                    self.shared_edit(cx, |n| n.set_role(&id, user, None));
                }
            }
            (Modal::JoinLink, Event::Confirm) => {
                let link = self.join_text(cx);
                if let Ok(invite) = mixtape_sync::ListenInvite::parse(&link)
                    && link.trim_start().starts_with(mixtape_sync::listen::LISTEN_SCHEME)
                {
                    self.close_overlays(window, cx);
                    self.join_listening(invite, cx);
                } else if !link.is_empty() && !self.sharing.busy {
                    self.join_shared(link, window, cx);
                }
            }
            (Modal::EditShared { id }, Event::Confirm) => {
                let title = self.sharing.title.read(cx).value().trim().to_owned();
                let description = self.sharing.description.read(cx).value().trim().to_owned();
                let Some(view) = self.sharing.view(&id).cloned() else { return };
                if !title.is_empty() && title != view.title {
                    self.shared_edit(cx, |n| n.set_title(&id, &title));
                }
                if description != view.description {
                    self.shared_edit(cx, |n| n.set_description(&id, &description));
                }
                if self.sharing.message.is_none() {
                    self.close_overlays(window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn sharing_dialog(&self, modal: &Modal, emit: &Emit, cx: &mut Context<Self>) -> Option<AnyElement> {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let message = self.sharing.message.clone().map(|(ok, text)| {
            Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
        });
        let c = cx.theme().colors.clone();
        match modal {
            Modal::ShareLink { id, role, single_use, link } => {
                let view = self.sharing.view(id)?;
                let me = self.sharing.me();
                let owner = view.my_role == Some(Role::Owner);
                let role_button = |i: usize, label: String, on_role: bool| {
                    Button::new(("share-role", i))
                        .label(label)
                        .size(ButtonSize::Small)
                        .variant(if on_role { ButtonVariant::Primary } else { ButtonVariant::Secondary })
                        .on_click(on(Event::Pick(i)))
                };
                let link_row: AnyElement = match link {
                    Some(link) => div()
                        .flex()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .h(px(40.0))
                                .px(px(12.0))
                                .rounded(px(8.0))
                                .bg(c.surface.alpha(0.7))
                                .border_1()
                                .border_color(c.text_primary.alpha(0.08))
                                .overflow_hidden()
                                .child(mono(link.clone(), cx).truncate()),
                        )
                        .child(
                            Button::new("share-copy")
                                .label(t!("share-copy"))
                                .icon(IconName::Copy)
                                .on_click(on(Event::Copy(link.clone()))),
                        )
                        .into_any_element(),
                    None => note(t!("invite-link-hint"), cx).into_any_element(),
                };
                let members = view.members.iter().enumerate().map(|(i, m)| {
                    let mine = Some(m.user) == me;
                    let name = person(m.pseudo.as_deref(), &m.user);
                    let shown = if mine { t!("share-you", name = name.clone()) } else { name.clone() };
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(Avatar::new(peer_for(&name, &m.user, None)).diameter(28.0))
                        .child(div().flex_1().text_size(px(14.0)).child(shown))
                        .child(Badge::new(role_name(m.role)))
                        .when(owner && m.role != Role::Owner, |d| {
                            d.child(
                                IconButton::new(("share-remove", i), IconName::Close, t!("share-remove"))
                                    .size(px(26.0), px(14.0))
                                    .on_click(on(Event::Remove(i))),
                            )
                        })
                });
                Some(
                    DialogFrame::new("dlg-share-link")
                        .title(t!("share-title", title = view.title.clone()))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(opt(message))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(field_label(t!("share-role"), cx))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.0))
                                        .child(role_button(0, t!("role-editor"), *role == Role::Editor))
                                        .child(role_button(1, t!("role-reader"), *role == Role::Reader)),
                                )
                                .child(
                                    Switch::new("share-single", *single_use)
                                        .label(t!("invite-single-use"))
                                        .description(t!("invite-expiry-note"))
                                        .on_click(on(Event::Set(!*single_use))),
                                ),
                        )
                        .child(link_row)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .pt(px(14.0))
                                .border_t_1()
                                .border_color(c.text_primary.alpha(0.07))
                                .child(field_label(t!("share-members", count = view.members.len()), cx))
                                .children(members),
                        )
                        .footer(
                            Button::new("share-close")
                                .label(t!("dialog-close"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .footer(
                            Button::new("share-create")
                                .label(if link.is_some() { t!("invite-new-link") } else { t!("invite-create-link") })
                                .icon(IconName::Link)
                                .disabled(!owner)
                                .on_click(on(Event::Confirm)),
                        )
                        .into_any_element(),
                )
            }
            Modal::JoinLink => {
                let text = self.join_text(cx);
                let preview: AnyElement = if text.trim().is_empty() {
                    note(t!("join-hint"), cx).into_any_element()
                } else {
                    match Invite::parse(&text) {
                        Ok(inv) => {
                            let (mono_text, color) = super::ytmusic::placeholder(&inv.title, &inv.playlist.to_string());
                            let expired = inv.capability.is_expired(now_ms());
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.0))
                                .child(Cover::new(mono_text, color).size(px(56.0)).radius(px(10.0)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div().text_size(px(17.0)).font_weight(FontWeight::BOLD).child(t!(
                                                "invite-title",
                                                name = inv.inviter.clone().unwrap_or_else(|| short(&inv.playlist.owner)),
                                                playlist = inv.title.clone()
                                            )),
                                        )
                                        .child(note(
                                            t!(
                                                "join-meta",
                                                tracks = inv.track_count,
                                                role = role_name(inv.capability.capability.role)
                                            ),
                                            cx,
                                        ))
                                        .when(expired, |d| {
                                            d.child(Badge::new(t!("join-expired")).tone(Tone::Danger))
                                        }),
                                )
                                .into_any_element()
                        }
                        Err(_) => Banner::new(Tone::Warning, t!("join-invalid")).into_any_element(),
                    }
                };
                Some(
                    DialogFrame::new("dlg-join")
                        .title(t!("join-title"))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(opt(message))
                        .child(TextField::new(&self.sharing.join).icon(IconName::Link))
                        .child(preview)
                        .child(note(t!("invite-body"), cx))
                        .footer(
                            Button::new("join-cancel")
                                .label(t!("invite-decline"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .footer(
                            Button::new("join-confirm")
                                .label(t!("invite-join"))
                                .loading(self.sharing.busy)
                                .disabled(
                                    Invite::parse(&text).is_err()
                                        && mixtape_sync::ListenInvite::parse(&text).is_err(),
                                )
                                .on_click(on(Event::Confirm)),
                        )
                        .into_any_element(),
                )
            }
            Modal::EditShared { .. } => Some(
                DialogFrame::new("dlg-edit-shared")
                    .title(t!("edit-title"))
                    .on_close(t!("dialog-close"), on(Event::Close))
                    .child(opt(message))
                    .child(field_label(t!("np-name"), cx))
                    .child(TextField::new(&self.sharing.title))
                    .child(field_label(t!("edit-description"), cx))
                    .child(TextField::new(&self.sharing.description))
                    .child(note(t!("edit-note"), cx))
                    .footer(
                        Button::new("edit-cancel")
                            .label(t!("dialog-cancel"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(on(Event::Close)),
                    )
                    .footer(Button::new("edit-save").label(t!("edit-save")).on_click(on(Event::Confirm)))
                    .into_any_element(),
            ),
            _ => None,
        }
    }

    // ── Écran Playlist partagée ───────────────────────────────────────────

    fn sharing_status_banner(&self) -> Option<Banner> {
        match &self.sharing.state {
            ServiceState::Starting => Some(Banner::new(Tone::Info, t!("share-starting"))),
            ServiceState::Failed(e) => Some(
                Banner::new(Tone::Danger, t!("share-failed-title")).description(e.clone()),
            ),
            ServiceState::Ready => None,
        }
    }

    pub(super) fn shared_playlist_page(&self, id: PlaylistId, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self.sharing.view(&id).cloned() else {
            return div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .children(self.sharing_status_banner())
                .child(EmptyState::new(IconName::Users, t!("shared-missing")))
                .into_any_element();
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let (monogram, color) = playlist_cover(&view);
        let can_edit = view.my_role.is_some_and(Role::can_edit);
        let owner = view.my_role == Some(Role::Owner);
        let diag = self.sharing.diag.clone();
        let online_peers = diag
            .as_ref()
            .map(|d| d.peers.iter().filter(|p| p.playlist == id && matches!(p.link, LinkKind::Direct | LinkKind::Relay)).count())
            .unwrap_or(0);
        let total_ms: u64 = view.tracks.iter().map(|t| u64::from(t.track.duration_ms.unwrap_or(0))).sum();
        let can_add_current = can_edit && self.current_shareable().is_some();

        let header = div()
            .flex()
            .items_end()
            .gap(px(24.0))
            .child(Cover::new(monogram, color).size(px(150.0)).radius(px(14.0)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(
                                t!(
                                    "shared-eyebrow",
                                    role = view.my_role.map(role_name).unwrap_or_default()
                                )
                                .to_uppercase(),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme.typography.size_xl * 1.4))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(view.title.clone()),
                    )
                    .when(!view.description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(14.0))
                                .text_color(c.text_secondary.hsla())
                                .child(view.description.clone()),
                        )
                    })
                    .child(note(
                        t!(
                            "shared-meta",
                            tracks = view.tracks.len(),
                            duration = format_duration(total_ms),
                            members = view.members.len(),
                            online = online_peers
                        ),
                        cx,
                    )),
            );

        let conflicts = view.rejections.len();
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(
                Button::new("shared-play")
                    .label(t!("pl-play"))
                    .icon(IconName::Play)
                    .disabled(view.tracks.is_empty())
                    .on_click(cx.listener(move |this, _, _, cx| this.play_shared(id, 0, cx))),
            )
            .when(owner, |d| {
                d.child(
                    Button::new("shared-invite")
                        .label(t!("pl-invite"))
                        .icon(IconName::UserPlus)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |this, _, window, cx| this.open_share_link(id, window, cx))),
                )
            })
            .when(can_edit, |d| {
                d.child(
                    Button::new("shared-edit")
                        .label(t!("menu-edit"))
                        .icon(IconName::Edit)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |this, _, window, cx| this.open_edit(id, window, cx))),
                )
                .child(
                    Button::new("shared-add-current")
                        .label(t!("shared-add-current"))
                        .icon(IconName::Plus)
                        .variant(ButtonVariant::Secondary)
                        .disabled(!can_add_current)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(track) = this.current_shareable() {
                                this.shared_edit(cx, |n| n.push_track(&id, &track));
                            }
                        })),
                )
            })
            .child(
                Button::new("shared-listen")
                    .label(t!("listen-together"))
                    .icon(IconName::Headphones)
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_start_listen(None, Some(id), window, cx)
                    })),
            )
            .child(
                Button::new("shared-activity")
                    .label(t!("activity-title"))
                    .icon(IconName::List)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_activity(id, cx))),
            )
            .child(
                Button::new("shared-conflicts")
                    .label(t!("conflicts-button", count = conflicts))
                    .icon(if conflicts > 0 { IconName::Warning } else { IconName::Check })
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(Screen::SharedConflicts(id), cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("shared-leave")
                    .label(t!("menu-leave"))
                    .icon(IconName::LogOut)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.shared_edit(cx, |n| n.leave(&id));
                        this.navigate(Screen::Library, cx);
                    })),
            );

        let count = view.tracks.len();
        let rows = view.tracks.iter().enumerate().map(|(i, entry)| {
            let t = &entry.track;
            let title = t.title.clone().unwrap_or_else(|| t.id.clone());
            let artist = t.artist.clone().unwrap_or_default();
            let added = entry
                .added_by
                .map(|k| person(entry.added_by_pseudo.as_deref(), &k))
                .unwrap_or_default();
            let hover = c.text_primary.alpha(0.05);
            div()
                .id(("shared-row", i))
                .flex()
                .items_center()
                .gap(px(12.0))
                .h(px(52.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                    if ev.click_count() >= 2 {
                        this.play_shared(id, i, cx);
                    }
                }))
                .child(
                    div()
                        .w(px(28.0))
                        .flex_none()
                        .text_size(px(13.0))
                        .text_color(c.text_secondary.hsla())
                        .child((i + 1).to_string()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().text_size(px(14.0)).font_weight(FontWeight::MEDIUM).child(title))
                        .child(div().truncate().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(artist)),
                )
                .child(div().flex_none().child(icons::service_icon(t.provider)))
                .child(
                    div()
                        .w(px(120.0))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(added),
                )
                .child(
                    div()
                        .w(px(48.0))
                        .flex_none()
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t.duration_ms.map(|d| format_duration(u64::from(d))).unwrap_or_default()),
                )
                .when(can_edit, |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(2.0))
                            .child(
                                IconButton::new(("shared-up", i), IconName::ArrowUp, t!("menu-move-up"))
                                    .size(px(26.0), px(14.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if i > 0 {
                                            this.shared_edit(cx, |n| n.move_track(&id, i, i - 1));
                                        }
                                    })),
                            )
                            .child(
                                IconButton::new(("shared-down", i), IconName::ArrowDown, t!("menu-move-down"))
                                    .size(px(26.0), px(14.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if i + 1 < count {
                                            this.shared_edit(cx, |n| n.move_track(&id, i, i + 1));
                                        }
                                    })),
                            )
                            .child(
                                IconButton::new(("shared-remove", i), IconName::Trash, t!("menu-remove-playlist"))
                                    .size(px(26.0), px(14.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.shared_edit(cx, |n| n.remove_track(&id, i));
                                    })),
                            ),
                    )
                })
        });
        let table = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.0))
            .when(view.tracks.is_empty(), |d| {
                d.child(
                    EmptyState::new(IconName::List, t!("shared-empty-title")).body(if can_edit {
                        t!("shared-empty-body")
                    } else {
                        t!("shared-empty-reader")
                    }),
                )
            })
            .children(rows);

        let me = self.sharing.me();
        let members = view.members.iter().map(|m| {
            let name = person(m.pseudo.as_deref(), &m.user);
            let mine = Some(m.user) == me;
            let link = diag.as_ref().and_then(|d| {
                d.peers
                    .iter()
                    .filter(|p| p.playlist == id && p.user == m.user)
                    .map(|p| p.link)
                    .min_by_key(|l| match l {
                        LinkKind::Direct => 0,
                        LinkKind::Relay => 1,
                        LinkKind::Connecting => 2,
                        LinkKind::Offline => 3,
                    })
            });
            let online = if mine { Some(true) } else { link.map(|l| matches!(l, LinkKind::Direct | LinkKind::Relay)) };
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(Avatar::new(peer_for(&name, &m.user, online)).diameter(30.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(if mine {
                            t!("share-you", name = name.clone())
                        } else {
                            name.clone()
                        }))
                        .child(note(role_name(m.role), cx)),
                )
                .children((!mine).then(|| link_badge(link.unwrap_or(LinkKind::Offline))))
        });
        let side = card(cx)
            .w(px(280.0))
            .flex_none()
            .child(heading(t!("share-members", count = view.members.len())))
            .children(members)
            .child(
                Button::new("shared-diag")
                    .label(t!("net-diagnostic"))
                    .icon(IconName::Globe)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_tab = super::settings_page::SettingsTab::Network;
                        this.navigate(Screen::Settings, cx);
                    })),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .children(self.sharing_status_banner())
            .children(self.sharing.message.clone().map(|(ok, text)| {
                Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
            }))
            .when(view.my_role.is_none(), |d| {
                d.child(Banner::new(Tone::Warning, t!("shared-revoked")))
            })
            .child(header)
            .child(actions)
            .child(div().flex().items_start().gap(px(26.0)).child(table).child(side))
            .into_any_element()
    }

    // ── Écran Conflits ────────────────────────────────────────────────────

    pub(super) fn conflicts_page(&self, id: PlaylistId, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self.sharing.view(&id).cloned() else {
            return EmptyState::new(IconName::Users, t!("shared-missing")).into_any_element();
        };
        let theme = cx.theme();
        let list: AnyElement = if view.rejections.is_empty() {
            EmptyState::new(IconName::Check, t!("conflicts-none-title"))
                .tone(Tone::Success)
                .body(t!("conflicts-none-body"))
                .into_any_element()
        } else {
            card(cx)
                .children(view.rejections.iter().map(|r| {
                    let name = person(r.author_pseudo.as_deref(), &r.author);
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(Avatar::new(peer_for(&name, &r.author, None)).diameter(30.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_size(px(14.0)).font_weight(FontWeight::MEDIUM).child(t!(
                                    "conflict-row",
                                    name = name.clone(),
                                    count = r.operations
                                )))
                                .child(note(reason_text(r.reason), cx)),
                        )
                        .child(mono(short(&r.device), cx))
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(820.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        Button::new("conflicts-back")
                            .label(view.title.clone())
                            .icon(IconName::ChevronRight)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(move |this, _, _, cx| this.navigate(Screen::Shared(id), cx))),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme.typography.size_xl))
                    .font_weight(FontWeight::BOLD)
                    .child(t!("conflicts-title")),
            )
            .child(note(t!("conflicts-intro"), cx))
            .child(list)
            .child(
                card(cx)
                    .child(heading(t!("conflicts-rules")))
                    .child(note(t!("conflicts-rule-move"), cx))
                    .child(note(t!("conflicts-rule-moves"), cx))
                    .child(note(t!("conflicts-rule-revoke"), cx))
                    .child(note(t!("conflicts-rule-grant"), cx)),
            )
            .into_any_element()
    }

    // ── Réglages › Réseau ─────────────────────────────────────────────────

    pub(super) fn network_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let s = &self.sharing;
        let field = |label: String, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.0))
                .child(field_label(label, cx))
                .child(TextField::new(input))
        };
        let network = card(cx)
            .child(heading(t!("net-section")))
            .child(
                div()
                    .flex()
                    .gap(px(16.0))
                    .child(field(t!("net-relay"), &s.relay))
                    .child(field(t!("net-dns"), &s.dns)),
            )
            .child(note(t!("net-relay-note"), cx))
            .child(
                div()
                    .flex()
                    .gap(px(16.0))
                    .child(field(t!("net-pseudo"), &s.pseudo))
                    .child(div().flex_1()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        Button::new("net-apply")
                            .label(t!("net-apply"))
                            .loading(s.state == ServiceState::Starting)
                            .on_click(cx.listener(|this, _, _, cx| this.apply_network(cx))),
                    )
                    .children(s.message.clone().map(|(ok, text)| {
                        div()
                            .text_size(px(13.0))
                            .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                            .child(text)
                    })),
            );

        let state_badge = match &s.state {
            ServiceState::Starting => Badge::new(t!("net-starting")).tone(Tone::Info).dot(),
            ServiceState::Failed(_) => Badge::new(t!("net-failed")).tone(Tone::Danger).dot(),
            ServiceState::Ready if self.settings.network.offline => Badge::new(t!("net-offline")).dot(),
            ServiceState::Ready => Badge::new(t!("net-online")).tone(Tone::Success).dot(),
        };
        let offline = self.settings.network.offline;
        let mut diag_card = card(cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(heading(t!("net-diagnostic")))
                    .child(div().flex_1())
                    .child(state_badge),
            )
            .children(match &s.state {
                ServiceState::Failed(e) => Some(Banner::new(Tone::Danger, t!("share-failed-title")).description(e.clone())),
                _ => None,
            })
            .child(
                Switch::new("net-offline", offline)
                    .label(t!("net-work-offline"))
                    .description(t!("net-work-offline-body"))
                    .disabled(s.busy || s.service.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_offline(!offline, cx))),
            );

        if let Some(d) = &s.diag {
            let copy = |id: &'static str, value: String| {
                IconButton::new(id, IconName::Copy, t!("share-copy"))
                    .size(px(24.0), px(13.0))
                    .on_click(move |_, _, cx: &mut App| cx.write_to_clipboard(ClipboardItem::new_string(value.clone())))
            };
            let relay_label = match &d.relay {
                RelayChoice::Default => t!("net-relay-default"),
                RelayChoice::Custom(urls) => urls.join(", "),
                RelayChoice::Disabled => t!("net-disabled"),
            };
            let home: AnyElement = if d.home_relays.is_empty() {
                note(t!("net-no-home-relay"), cx).into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(d.home_relays.iter().map(|(url, ok)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(mono(url.clone(), cx))
                            .child(if *ok {
                                Badge::new(t!("net-connected")).tone(Tone::Success)
                            } else {
                                Badge::new(t!("net-not-connected")).tone(Tone::Warning)
                            })
                    }))
                    .into_any_element()
            };
            let addrs = if d.direct_addrs.is_empty() {
                t!("net-none")
            } else {
                d.direct_addrs.iter().map(ToString::to_string).collect::<Vec<_>>().join("  ·  ")
            };
            diag_card = diag_card
                .child(kv(
                    t!("net-device"),
                    div().flex().items_center().gap(px(6.0)).child(mono(short(&d.device), cx)).child(copy("net-copy-device", d.device.to_z32())),
                    cx,
                ))
                .child(kv(
                    t!("net-user"),
                    div().flex().items_center().gap(px(6.0)).child(mono(short(&d.user), cx)).child(copy("net-copy-user", d.user.to_z32())),
                    cx,
                ))
                .child(kv(t!("net-relay"), div().text_size(px(13.0)).child(relay_label), cx))
                .child(kv(t!("net-home-relay"), home, cx))
                .child(kv(
                    t!("net-dns"),
                    mono(d.dns_host.clone().unwrap_or_else(|| t!("net-disabled")), cx),
                    cx,
                ))
                .child(kv(t!("net-direct"), mono(addrs, cx).truncate(), cx));

            let peers: AnyElement = if d.peers.is_empty() {
                note(t!("net-no-peers"), cx).into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(d.peers.iter().map(|p| {
                        let name = person(p.pseudo.as_deref(), &p.user);
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .py(px(6.0))
                            .border_b_1()
                            .border_color(c.text_primary.alpha(0.05))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(Avatar::new(peer_for(&name, &p.user, None)).diameter(24.0))
                                    .child(div().w(px(130.0)).truncate().text_size(px(13.0)).child(name.clone()))
                                    .child(div().flex_1().truncate().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(p.playlist_title.clone()))
                                    .child(mono(short(&p.device), cx))
                                    .child(div().w(px(64.0)).text_size(px(12.0)).child(p.rtt_ms.map(|r| format!("{r} ms")).unwrap_or_default()))
                                    .child(div().w(px(110.0)).text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(p.last_sync_ms.map(ago).unwrap_or_default()))
                                    .child(link_badge(p.link)),
                            )
                            .children(p.last_error.clone().filter(|_| p.link == LinkKind::Offline).map(|e| {
                                div().pl(px(34.0)).text_size(px(11.0)).text_color(c.text_secondary.hsla()).child(e)
                            }))
                    }))
                    .into_any_element()
            };
            diag_card = diag_card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .pt(px(10.0))
                        .border_t_1()
                        .border_color(c.text_primary.alpha(0.07))
                        .child(heading(t!("net-peers")))
                        .child(div().flex_1())
                        .child(
                            Button::new("net-sync-now")
                                .label(t!("net-sync-now"))
                                .icon(IconName::Sync)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .loading(s.busy)
                                .disabled(offline)
                                .on_click(cx.listener(|this, _, _, cx| this.sync_now(cx))),
                        ),
                )
                .child(peers);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(900.0))
            .child(network)
            .child(diag_card)
            .into_any_element()
    }

    /// Entrée de la barre latérale « Rejoindre par lien ».
    pub(super) fn join_button(&self, cx: &mut Context<Self>) -> IconButton {
        IconButton::new("join-playlist", IconName::Link, t!("join-title"))
            .size(px(28.0), px(16.0))
            .on_click(cx.listener(|this, _, window, cx| this.open_join(window, cx)))
    }
}

impl AppShell {
    /// Ouvre le dialogue Rejoindre avec un lien reçu du système.
    fn join_link_on_ready(&mut self, link: String, cx: &mut Context<Self>) {
        if link.starts_with(mixtape_sync::listen::LISTEN_SCHEME) {
            if let Ok(invite) = mixtape_sync::ListenInvite::parse(&link) {
                self.join_listening(invite, cx);
            }
            return;
        }
        self.sharing.queued_link = Some(link);
        self.sharing.message = None;
        self.menu = None;
        self.modal = Some(Modal::JoinLink);
        cx.notify();
    }

    /// Lien du dialogue Rejoindre : la saisie, sinon le lien reçu du système.
    fn join_text(&self, cx: &App) -> String {
        let typed = self.sharing.join.read(cx).value().trim().to_owned();
        if typed.is_empty() {
            self.sharing.queued_link.clone().unwrap_or_default()
        } else {
            typed
        }
    }
}

fn opt(el: Option<Banner>) -> AnyElement {
    match el {
        Some(b) => b.into_any_element(),
        None => div().into_any_element(),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// `true` si l'argument de ligne de commande est un lien d'invitation.
pub fn is_invite_link(arg: &str) -> bool {
    arg.starts_with(mixtape_sync::invite::SCHEME)
        || arg.starts_with(mixtape_sync::listen::LISTEN_SCHEME)
}
