//! Partage P2P des playlists dans l'application (milestone 9).
//!
//! - le nœud iroh tourne dans [`mixtape_sync::Service`], démarré en arrière-plan ;
//! - l'interface lit un instantané (`playlists`, `diag`), relu quand le nœud
//!   signale un changement ;
//! - écrans : Playlist partagée, Conflits, et Réglages › Réseau (adresses de
//!   relais et d'annuaire, diagnostic réseau) ;
//! - dialogues : Création (dans « Nouvelle playlist »), Édition, Invitation
//!   (lien à copier), Rejoindre (lien collé ou ouvert depuis le système).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mixtape_sync::{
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

/// Durée de validité d'un lien d'invitation.
const INVITE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Debug, Clone, PartialEq)]
pub enum ServiceState {
    Starting,
    Ready,
    Failed(String),
}

/// Résultats coûteux du nœud (chaque appel rejoue l'historique Loro de la playlist),
/// gardés jusqu'à la prochaine actualisation du partage.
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
    /// Résultat de la dernière action : (réussie, message).
    pub(in crate::shell) message: Option<(bool, String)>,
    busy: bool,
    generation: u64,
    ticks: u32,
    /// Lien reçu au lancement (`mixtape mixtape://join/…`), ouvert dès que le nœud est prêt.
    pending_link: Option<String>,
    /// Lien à proposer dans le dialogue Rejoindre tant que le champ est vide.
    queued_link: Option<String>,
    /// Playlists importées dont la pochette a déjà été tentée.
    covers_tried: std::collections::HashSet<PlaylistId>,
    /// Amis déjà invités depuis le dialogue Inviter ouvert.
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

    /// Fil d'activité d'une playlist, calculé une fois entre deux actualisations.
    pub(in crate::shell) fn activity_of(
        &self,
        id: &PlaylistId,
    ) -> Rc<Vec<Activity>> {
        if let Some(hit) = self.memo.borrow().activity.get(id) {
            return Rc::clone(hit);
        }
        // Pas de service (pas encore prêt) : rien à garder.
        let Some(service) = &self.service else {
            return Rc::default();
        };
        let fresh = Rc::new(service.node().activity(id));
        self.memo.borrow_mut().activity.insert(*id, Rc::clone(&fresh));
        fresh
    }

    /// Versions de l'historique d'une playlist, calculées une fois entre deux actualisations.
    pub(in crate::shell) fn versions_of(
        &self,
        id: &PlaylistId,
    ) -> Rc<Vec<Version>> {
        if let Some(hit) = self.memo.borrow().versions.get(id) {
            return Rc::clone(hit);
        }
        // Pas de service (pas encore prêt) : rien à garder.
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

fn error_text(e: &mixtape_sync::Error) -> String {
    match e {
        mixtape_sync::Error::InviteExpired => t!("join-expired"),
        mixtape_sync::Error::BadInvite(_) | mixtape_sync::Error::BadSignature => t!("join-invalid"),
        mixtape_sync::Error::Forbidden(_) => t!("share-forbidden", error = e.to_string()),
        _ => t!("share-error", error = e.to_string()),
    }
}

impl AppShell {
    // ── Cycle de vie du service ───────────────────────────────────────────

    /// (Re)démarre le nœud avec les réglages réseau courants.
    pub(in crate::shell) fn start_sharing(
        &mut self,
        cx: &mut Context<Self>,
    ) {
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
                        // Ma photo part avec la présence ; ma clé l'affiche partout.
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

    /// Choisit une photo de profil, l'enregistre et l'envoie aux amis.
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
            // Décodage et réduction hors du fil d'affichage.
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

    /// Lien d'invitation passé en argument au lancement.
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
        // L'historique a pu changer : les résultats gardés ne valent plus.
        *self.sharing.memo.get_mut() = Memo::default();
        if let Some(service) = &self.sharing.service {
            self.sharing.playlists = service.node().playlists();
            self.sharing.diag = Some(service.node().diagnostics());
        }
        self.rebuild_collections();
    }

    /// Appelé à chaque battement de l'interface (200 ms).
    pub(in crate::shell) fn sharing_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.sharing.service.clone() else {
            return;
        };
        self.sharing.ticks = self.sharing.ticks.wrapping_add(1);
        // Le diagnostic (RTT, chemins) bouge sans événement : relu toutes les 2 s.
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
        // Mise à jour : nouvelle vérification toutes les 6 h ; progression redessinée.
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(6 * 3600 * 5) {
            self.check_update(cx);
        }
        if matches!(self.polish.update, crate::shell::polish::UpdateState::Downloading(..)) {
            cx.notify();
        }
        // Import interrompu : la correspondance reprend toute seule.
        self.import_step(cx);
    }

    /// Playlist importée sans pochette, que je peux modifier : mosaïque de ses
    /// premières pochettes (une tentative par playlist et par lancement).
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
        result: mixtape_sync::Result<()>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => self.refresh_sharing(),
            Err(e) => self.sharing.message = Some((false, error_text(&e))),
        }
        cx.notify();
    }

    // ── Actions ───────────────────────────────────────────────────────────

    pub(in crate::shell) fn shared_edit(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mixtape_sync::Node) -> mixtape_sync::Result<()>,
    ) {
        let Some(service) = self.service(cx) else {
            return;
        };
        let result = f(service.node());
        self.report(result, cx);
    }

    /// Lit la playlist partagée à partir de la piste `start`.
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

    // ── Dialogues ─────────────────────────────────────────────────────────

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

    /// (Re)génère le lien du dialogue d'invitation pour ces options.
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
            // « Jamais » : dix ans.
            _ => Duration::from_secs(10 * 365 * 24 * 3600),
        };
        let link = self
            .sharing
            .service
            .as_ref()
            .and_then(|s| s.node().invite(&id, role, ttl, single_use).ok());
        self.modal = Some(Modal::ShareLink { id, role, single_use, link, expiry });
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

    /// Événements des dialogues du partage.
    pub(in crate::shell) fn sharing_modal_event(
        &mut self,
        modal: Modal,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (modal, ev) {
            (Modal::ShareLink { id, role, single_use, expiry, .. }, Event::Pick(i)) => {
                let (role, expiry) = if i >= 10 {
                    (role, (i - 10) as u8)
                } else {
                    (if i == 0 { Role::Editor } else { Role::Reader }, expiry)
                };
                self.share_link(id, role, single_use, expiry, cx);
            }
            (Modal::ShareLink { id, role, expiry, .. }, Event::Set(single_use)) => {
                self.share_link(id, role, single_use, expiry, cx);
            }
            (Modal::ShareLink { id, role, .. }, Event::Invite(i)) => {
                let target = self
                    .social
                    .friends
                    .get(i)
                    .map(|f| (f.user, person(f.pseudo.as_deref(), &f.user)));
                if let Some((user, name)) = target {
                    let sent = self
                        .sharing
                        .service
                        .as_ref()
                        .is_some_and(|s| s.node().offer(&id, user, role).is_ok());
                    self.sharing.message = Some(if sent {
                        self.sharing.invited.insert(user);
                        (true, t!("invite-sent-ok", name = name))
                    } else {
                        (false, t!("invite-sent-fail", name = name))
                    });
                }
            }
            (Modal::ShareLink { .. }, Event::Copy(link)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
                self.sharing.message = Some((true, t!("share-copied")));
            }
            (Modal::ShareLink { id, role, single_use, expiry, .. }, Event::Secondary) => {
                self.shared_edit(cx, |n| n.revoke_links(&id));
                if self.sharing.message.is_none() {
                    self.sharing.message = Some((true, t!("invite-revoked")));
                }
                // Le lien affiché était révoqué aussi : un nouveau le remplace.
                self.share_link(id, role, single_use, expiry, cx);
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
            _ => {}
        }
        cx.notify();
    }

    pub(in crate::shell) fn sharing_dialog(
        &self,
        modal: &Modal,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let message = self
            .sharing
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text));
        let c = cx.theme().colors.clone();
        match modal {
            Modal::ShareLink { id, role, single_use, link, expiry } => {
                let view = self.sharing.view(id)?;
                let owner = view.my_role == Some(Role::Owner);
                let active =
                    self.sharing.service.as_ref().map(|s| s.node().active_links(id)).unwrap_or(0);
                let (mono_text, placeholder_color) = playlist_cover(view);
                let entry = self.playlists.iter().find(|p| p.id == *id);
                let color = entry.map_or(placeholder_color, |p| p.color);
                let cover = entry.and_then(|p| self.playlist_image(p));
                // Amis de l'application : ceux en ligne d'abord, invitables en un clic.
                let mut friends: Vec<(usize, _)> = self.social.friends.iter().enumerate().collect();
                friends.sort_by_key(|(_, f)| !f.online());
                let friend_rows = friends
                    .into_iter()
                    .map(|(i, f)| {
                        let name = person(f.pseudo.as_deref(), &f.user);
                        let member = view.members.iter().find(|m| m.user == f.user).map(|m| m.role);
                        let online = f.online();
                        let action: AnyElement = if let Some(role) = member {
                            Badge::new(role_name(role)).into_any_element()
                        } else if self.sharing.invited.contains(&f.user) {
                            Badge::new(t!("invite-friend-sent"))
                                .tone(Tone::Success)
                                .icon(IconName::Check)
                                .into_any_element()
                        } else {
                            Button::new(("invite-friend", i))
                                .label(t!("invite-friend-send"))
                                .icon(IconName::UserPlus)
                                .size(ButtonSize::Small)
                                .disabled(!online || !owner)
                                .on_click(on(Event::Invite(i)))
                                .into_any_element()
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .child(
                                Avatar::new(peer_for(&name, &f.user, Some(online))).diameter(32.0),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(if online {
                                                c.success.hsla()
                                            } else {
                                                c.text_secondary.hsla()
                                            })
                                            .child(if online {
                                                t!("net-online")
                                            } else {
                                                t!("net-offline")
                                            }),
                                    ),
                            )
                            .child(action)
                    })
                    .collect::<Vec<_>>();
                let friends_block: AnyElement = if friend_rows.is_empty() {
                    note(t!("invite-friends-empty"), cx).into_any_element()
                } else {
                    div()
                        .id("invite-friends")
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .max_h(px(196.0))
                        .overflow_y_scroll()
                        .p(px(4.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(c.text_primary.alpha(0.08))
                        .bg(c.surface.alpha(0.45))
                        .children(friend_rows)
                        .into_any_element()
                };
                let role_card = |i: usize, title: String, body: String, on_it: bool| {
                    div()
                        .id(("invite-role", i))
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .p(px(12.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if on_it {
                            c.accent.hsla()
                        } else {
                            c.text_primary.alpha(0.08)
                        })
                        .when(on_it, |d| d.bg(c.accent.alpha(0.06)))
                        .cursor_pointer()
                        .on_click(on(Event::Pick(i)))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(body),
                        )
                };
                let expiry_chip = |i: u8, label: String| {
                    let on_it = *expiry == i;
                    div()
                        .id(("invite-expiry", i as usize))
                        .h(px(32.0))
                        .px(px(12.0))
                        .flex()
                        .items_center()
                        .rounded(px(8.0))
                        .text_size(px(13.0))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if on_it {
                            c.accent.hsla()
                        } else {
                            c.text_primary.alpha(0.1)
                        })
                        .when(on_it, |d| {
                            d.bg(c.accent.alpha(0.08)).font_weight(FontWeight::SEMIBOLD)
                        })
                        .on_click(on(Event::Pick(10 + i as usize)))
                        .child(label)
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
                    None => note(t!("invite-owner-only"), cx).into_any_element(),
                };
                Some(
                    DialogFrame::new("dlg-share-link")
                        .width(580.0)
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(opt(message))
                        .child(
                            playlist_banner(cover.clone(), color, px(12.0)).h(px(132.0)).child(
                                div()
                                    .absolute()
                                    .left(px(16.0))
                                    .right(px(16.0))
                                    .bottom(px(14.0))
                                    .flex()
                                    .items_end()
                                    .gap(px(14.0))
                                    .child(
                                        div()
                                            .shadow(vec![BoxShadow {
                                                color: hsla(0.0, 0.0, 0.0, 0.45),
                                                offset: point(px(0.0), px(8.0)),
                                                blur_radius: px(20.0),
                                                spread_radius: px(0.0),
                                                inset: false,
                                            }])
                                            .rounded(px(10.0))
                                            .child(
                                                Cover::new(mono_text, color)
                                                    .image(cover)
                                                    .size(px(72.0))
                                                    .radius(px(10.0)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_w_0()
                                            .gap(px(3.0))
                                            .text_color(white())
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(22.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(t!(
                                                        "invite-dialog-title",
                                                        title = view.title.clone()
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .text_color(white().opacity(0.78))
                                                    .child(t!("invite-dialog-body")),
                                            ),
                                    ),
                            ),
                        )
                        .child(field_label(t!("share-role"), cx))
                        .child(
                            div()
                                .flex()
                                .gap(px(10.0))
                                .child(role_card(
                                    0,
                                    role_name(Role::Editor),
                                    t!("invite-role-editor"),
                                    *role == Role::Editor,
                                ))
                                .child(role_card(
                                    1,
                                    role_name(Role::Reader),
                                    t!("invite-role-reader"),
                                    *role == Role::Reader,
                                )),
                        )
                        .child(field_label(t!("invite-friends"), cx))
                        .child(friends_block)
                        .child(field_label(t!("invite-or-link"), cx))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(note(t!("invite-expires"), cx))
                                        .child(expiry_chip(0, t!("invite-24h")))
                                        .child(expiry_chip(1, t!("invite-7d")))
                                        .child(expiry_chip(2, t!("invite-never"))),
                                )
                                .child(
                                    Switch::new("share-single", *single_use)
                                        .label(t!("invite-single-use"))
                                        .on_click(on(Event::Set(!*single_use))),
                                ),
                        )
                        .child(link_row)
                        .child(note(t!("invite-link-note"), cx))
                        .footer(
                            Button::new("share-revoke")
                                .label(t!("invite-revoke", count = active))
                                .variant(ButtonVariant::Ghost)
                                .disabled(!owner || active == 0)
                                .on_click(on(Event::Secondary)),
                        )
                        .footer(
                            Button::new("share-done")
                                .label(t!("invite-done"))
                                .on_click(on(Event::Close)),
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
                            let (mono_text, color) =
                                crate::library::placeholder(&inv.title, &inv.playlist.to_string());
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
                                            div()
                                                .text_size(px(17.0))
                                                .font_weight(FontWeight::BOLD)
                                                .child(t!(
                                                    "invite-title",
                                                    name =
                                                        inv.inviter.clone().unwrap_or_else(|| {
                                                            short(&inv.playlist.owner)
                                                        }),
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
                                            d.child(
                                                Badge::new(t!("join-expired")).tone(Tone::Danger),
                                            )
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
            _ => None,
        }
    }

    // ── Écran Playlist partagée ───────────────────────────────────────────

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

    // ── Écran Conflits ────────────────────────────────────────────────────

    pub(in crate::shell) fn conflicts_page(
        &self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(t!(
                                            "conflict-row",
                                            name = name.clone(),
                                            count = r.operations
                                        )),
                                )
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
                div().flex().items_center().gap(px(12.0)).child(
                    Button::new("conflicts-back")
                        .label(view.title.clone())
                        .icon(IconName::ChevronRight)
                        .variant(ButtonVariant::Ghost)
                        .on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.navigate(Screen::Shared(id), cx)
                            }),
                        ),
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

    pub(in crate::shell) fn network_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let has_photo = crate::avatars::mine().is_some();
        let profile =
            card(cx).child(heading(t!("profile-section"))).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .child(Avatar::new(self.me_peer()).diameter(64.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("profile-photo-pick")
                                            .label(if has_photo {
                                                t!("profile-photo-change")
                                            } else {
                                                t!("profile-photo-pick")
                                            })
                                            .icon(IconName::Import)
                                            .size(ButtonSize::Small)
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.pick_avatar(cx)),
                                            ),
                                    )
                                    .when(has_photo, |d| {
                                        d.child(
                                            Button::new("profile-photo-remove")
                                                .label(t!("profile-photo-remove"))
                                                .size(ButtonSize::Small)
                                                .variant(ButtonVariant::Secondary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.remove_avatar(cx)
                                                })),
                                        )
                                    }),
                            )
                            .child(note(t!("profile-photo-note"), cx)),
                    ),
            );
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
            ServiceState::Ready if self.settings.network.offline => {
                Badge::new(t!("net-offline")).dot()
            }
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
                ServiceState::Failed(e) => {
                    Some(Banner::new(Tone::Danger, t!("share-failed-title")).description(e.clone()))
                }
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
                    .on_click(move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()))
                    })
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
                        div().flex().items_center().gap(px(8.0)).child(mono(url.clone(), cx)).child(
                            if *ok {
                                Badge::new(t!("net-connected")).tone(Tone::Success)
                            } else {
                                Badge::new(t!("net-not-connected")).tone(Tone::Warning)
                            },
                        )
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
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(mono(short(&d.device), cx))
                        .child(copy("net-copy-device", d.device.to_z32())),
                    cx,
                ))
                .child(kv(
                    t!("net-user"),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(mono(short(&d.user), cx))
                        .child(copy("net-copy-user", d.user.to_z32())),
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
                                    .child(
                                        Avatar::new(peer_for(&name, &p.user, None)).diameter(24.0),
                                    )
                                    .child(
                                        div()
                                            .w(px(130.0))
                                            .truncate()
                                            .text_size(px(13.0))
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .truncate()
                                            .text_size(px(12.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(p.playlist_title.clone()),
                                    )
                                    .child(mono(short(&p.device), cx))
                                    .child(div().w(px(64.0)).text_size(px(12.0)).child(
                                        p.rtt_ms.map(|r| format!("{r} ms")).unwrap_or_default(),
                                    ))
                                    .child(
                                        div()
                                            .w(px(110.0))
                                            .text_size(px(12.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(p.last_sync_ms.map(ago).unwrap_or_default()),
                                    )
                                    .child(link_badge(p.link)),
                            )
                            .children(
                                p.last_error.clone().filter(|_| p.link == LinkKind::Offline).map(
                                    |e| {
                                        div()
                                            .pl(px(34.0))
                                            .text_size(px(11.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(e)
                                    },
                                ),
                            )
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
            .child(self.diagnostic_header(cx))
            .child(profile)
            .child(network)
            .child(diag_card)
            .child(self.services_card(cx))
            .child(self.journal_card(cx))
            .into_any_element()
    }

    /// Entrée de la barre latérale « Rejoindre par lien ».
    pub(in crate::shell) fn join_button(
        &self,
        cx: &mut Context<Self>,
    ) -> IconButton {
        IconButton::new("join-playlist", IconName::Link, t!("join-title"))
            .size(px(28.0), px(16.0))
            .on_click(cx.listener(|this, _, window, cx| this.open_join(window, cx)))
    }
}

impl AppShell {
    /// Ouvre le dialogue Rejoindre avec un lien reçu du système.
    fn join_link_on_ready(
        &mut self,
        link: String,
        cx: &mut Context<Self>,
    ) {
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

/// `true` si l'argument de ligne de commande est un lien d'invitation.
pub fn is_invite_link(arg: &str) -> bool {
    arg.starts_with(mixtape_sync::invite::SCHEME)
        || arg.starts_with(mixtape_sync::listen::LISTEN_SCHEME)
}
