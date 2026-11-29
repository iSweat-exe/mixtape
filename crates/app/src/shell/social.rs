//! Écoute synchronisée et social (milestone 10).
//!
//! - **Écoute synchronisée** : l'hôte publie son état de lecture au nœud ; un
//!   invité charge la même piste avec son propre compte (ou une version
//!   équivalente par le repli YouTube Music), suit lecture et pause, et rattrape
//!   la position attendue quand il dérive.
//! - **Activité de la playlist**, **Amis** et **Fiche ami** : lus du nœud.
//! - **Notifications système** : invitation à écouter, ami arrivé, titres
//!   ajoutés (regroupés), connexion perdue ; avec les limites de la maquette.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::{Datelike, Local};
use mixtape_core::{ProviderId, TrackMeta, TrackRef};
use mixtape_sync::{
    Activity, ActivityKind, Command, Event as SyncEvent, Friend, GuestRights, LinkKind,
    ListenInvite, ListenStatus, ListenView, PlaybackState, PlaylistId, PublicKey, Role, Track,
};
use mixtape_ui::components::{
    Avatar, Badge, Banner, Button, ButtonSize, ButtonVariant, Cover, DialogFrame, EmptyState,
    IconButton, Peer, Switch, Tone, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::overlay::Modal;
use super::player_bar::provider_name;
use super::search::RemoteTrack;
use super::widgets::{card, clock, day_label, heading, note, peer_for, person, playlist_cover};
use super::{AppShell, Screen};
use crate::dialogs::{Emit, Event};

mod listen;
mod notifications;

/// Écart au-delà duquel un invité se recale.
const DRIFT_SEEK_MS: i64 = 350;
/// Écart affiché comme « décalé ».
const DRIFT_BAD_MS: i64 = 1000;
/// Délai minimal entre deux recalages (le flux doit se stabiliser).
const SEEK_COOLDOWN_MS: u64 = 2500;
/// Notifications de titres ajoutés : regroupées sur cette fenêtre.
const ADDS_WINDOW_MS: u64 = 5 * 60_000;
/// Jamais plus d'une notification par minute et par ami.
const PER_FRIEND_MS: u64 = 60_000;
/// Connexion perdue : prévenir après ce délai sans aucun pair.
const OFFLINE_AFTER_MS: u64 = 60_000;
const LISTEN_LINK_TTL: Duration = Duration::from_secs(6 * 3600);

use mixtape_core::now_ms;

/// Une notification envoyée (gardée pour l'aperçu des réglages).
#[derive(Debug, Clone)]
pub struct Sent {
    pub who: Option<(String, PublicKey)>,
    pub title: String,
    pub body: String,
    pub at_ms: u64,
}

/// Filtre du fil d'activité.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivityFilter {
    #[default]
    All,
    Adds,
    Removes,
    Listens,
    Members,
}

/// Titres ajoutés par un ami, en attente de notification groupée :
/// (début de la fenêtre, nom, clé, titres).
type PendingAdds = (u64, String, PublicKey, Vec<String>);

#[derive(Default)]
pub struct Social {
    pub listen: Option<ListenView>,
    pub friends: Vec<Friend>,
    activity: HashMap<PlaylistId, Vec<Activity>>,
    pub filter: ActivityFilter,
    /// Invitations à écouter affichées en bas de la fenêtre.
    toasts: Vec<ListenInvite>,
    /// Hôte : dernier état publié (piste, lecture, position, heure).
    published: Option<(Option<PlaybackState>, Vec<String>)>,
    /// Invité : piste demandée au moteur pour suivre l'hôte.
    following: Option<String>,
    /// Quand l'invité a relancé la piste de l'hôte pour la dernière fois.
    followed_at: u64,
    /// Vrai pendant que l'invité applique l'état de l'hôte : ces lectures et
    /// sauts-là ne sont pas des demandes à renvoyer à l'hôte.
    applying_host: bool,
    last_seek_ms: u64,
    seeks: Vec<u64>,
    resync: bool,
    // Notifications.
    pub recent: Vec<Sent>,
    /// Activités déjà vues, par playlist (remplacé à chaque relevé : borné par l'historique).
    seen: HashMap<PlaylistId, HashSet<String>>,
    /// Dernière notification par émetteur (ami, ou titre pour les anonymes).
    last_sent: HashMap<String, u64>,
    /// Arrivées déjà annoncées aujourd'hui : (ami, jour).
    joined_today: HashSet<(String, i32, u32)>,
    pending_adds: HashMap<(PlaylistId, [u8; 32]), PendingAdds>,
    offline_since: Option<u64>,
    offline_notified: bool,
    ticks: u32,
    pub message: Option<(bool, String)>,
    /// Amis dont on ne veut plus de notifications.
    pub muted: HashSet<PublicKey>,
    /// Dernière coupure : (début, retour), pour « Ce qui a changé ».
    pub last_offline: Option<(u64, u64)>,
    /// Conflits tranchés, et déjà annoncés par le dialogue « Modifications fusionnées ».
    pub resolved: HashSet<String>,
    pub announced: HashSet<String>,
    /// Une playlist a changé : chercher un conflit au prochain affichage.
    pub merge_check: bool,
}

fn track_key(t: &TrackRef) -> String {
    format!("{}:{}", t.provider.as_str(), t.id)
}

fn track_title(t: &TrackRef) -> String {
    t.title.clone().unwrap_or_else(|| t.id.clone())
}

fn provider_of(id: &str) -> Option<ProviderId> {
    id.parse().ok()
}

fn status_text(s: ListenStatus) -> (String, Tone) {
    match s {
        ListenStatus::Listening => (t!("listen-status-listening"), Tone::Success),
        ListenStatus::Buffering => (t!("listen-status-buffering"), Tone::Warning),
        ListenStatus::Paused => (t!("listen-status-paused"), Tone::Neutral),
        ListenStatus::Drifted => (t!("listen-status-drifted"), Tone::Danger),
    }
}

fn tone_color(tone: Tone, cx: &App) -> Hsla {
    let c = &cx.theme().colors;
    match tone {
        Tone::Success => c.success.hsla(),
        Tone::Warning => c.warning.hsla(),
        Tone::Danger => c.danger.hsla(),
        Tone::Info => c.accent.hsla(),
        _ => c.text_secondary.hsla(),
    }
}

/// Pastille « point + texte » (statut d'un participant, état de la session).
fn dot_label(text: String, tone: Tone, cx: &App) -> Div {
    let color = tone_color(tone, cx);
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(color)
        .child(div().size(px(6.0)).rounded_full().bg(color).flex_none())
        .child(text)
}

fn crumbs(parts: Vec<String>, cx: &App) -> Div {
    let c = &cx.theme().colors;
    let last = parts.len().saturating_sub(1);
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(12.0))
        .text_color(c.text_secondary.hsla())
        .children(parts.into_iter().enumerate().flat_map(|(i, p)| {
            let sep = (i > 0).then(|| div().child("/").into_any_element());
            let text = if i == last {
                div()
                    .text_color(cx.theme().colors.text_primary.hsla())
                    .child(p)
            } else {
                div().child(p)
            };
            sep.into_iter()
                .chain(std::iter::once(text.into_any_element()))
        }))
}

fn mono(text: String, cx: &App) -> Div {
    div()
        .font_family(cx.theme().typography.font_mono.clone())
        .text_size(px(11.0))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

fn offset_text(o: Option<i64>) -> String {
    match o {
        Some(0) => "0 ms".into(),
        Some(o) if o > 0 => format!("+{o} ms"),
        Some(o) => format!("{o} ms"),
        None => "…".into(),
    }
}

fn is_online(link: Option<LinkKind>) -> bool {
    matches!(link, Some(LinkKind::Direct | LinkKind::Relay))
}

impl AppShell {
    fn node_service(&self) -> Option<std::sync::Arc<mixtape_sync::Service>> {
        self.sharing.service_handle()
    }

    /// Piste avec ses métadonnées connues (titre, artiste, durée).
    pub(super) fn enrich(&self, track: &TrackRef) -> Option<TrackRef> {
        if !track.provider.is_shareable() {
            return None;
        }
        let mut t = track.clone();
        if let Some(r) = self.catalog.get(&t.id).filter(|r| r.provider == t.provider) {
            t.title = Some(r.title.clone());
            t.artist = Some(r.artist.clone());
            t.duration_ms = Some(r.duration_ms as u32);
            t.isrc = r.isrc.clone();
            if r.artwork_url.is_some() {
                t.artwork_url = r.artwork_url.clone();
            }
        }
        Some(t)
    }

    /// Fait connaître une piste reçue d'un pair au catalogue (pour la jouer).
    /// Pochette d'une piste reçue (sinon monogramme et couleur stables).
    pub(in crate::shell) fn track_cover(&self, t: &TrackRef, size: f32, radius: f32) -> Cover {
        let title = track_title(t);
        let (monogram, color) = crate::library::placeholder(&title, &t.id);
        let url = t
            .artwork_url
            .clone()
            .or_else(|| self.catalog.get(&t.id).and_then(|r| r.artwork_url.clone()))
            .or_else(|| self.artwork.url_for(t.provider, &t.id, None));
        Cover::new(monogram, color)
            .size(px(size))
            .radius(px(radius))
            .image(url.and_then(|u| self.artwork.lookup(&u)))
    }

    /// Pochette choisie d'une playlist partagée, si elle en a une.
    pub(in crate::shell) fn playlist_cover_image(
        &self,
        id: &PlaylistId,
    ) -> Option<std::path::PathBuf> {
        self.sharing
            .playlists()
            .iter()
            .find(|p| &p.id == id)
            .and_then(|p| p.settings.cover.as_deref())
            .and_then(super::manage::cover_path)
    }

    /// Piste connue seulement par sa référence : fiche minimale au catalogue.
    pub(super) fn ensure_catalog(&mut self, t: &TrackRef) {
        if let Some(known) = self.catalog.get_mut(&t.id) {
            // Fiche connue sans pochette : celle du pair la complète.
            if known.artwork_url.is_none() {
                known.artwork_url =
                    self.artwork
                        .url_for(t.provider, &t.id, t.artwork_url.as_deref());
            }
            return;
        }
        let meta = TrackMeta {
            title: track_title(t),
            artists: t.artist.clone().into_iter().collect(),
            album: None,
            duration_ms: t.duration_ms,
            isrc: t.isrc.clone(),
            artwork_url: self
                .artwork
                .url_for(t.provider, &t.id, t.artwork_url.as_deref()),
        };
        self.catalog
            .insert(t.id.clone(), RemoteTrack::from_meta(t, &meta));
    }

    fn connected_providers(&self) -> Vec<String> {
        ProviderId::SERVICES
            .into_iter()
            .filter(|p| self.provider_usable(*p))
            .map(|p| p.as_str().to_owned())
            .collect()
    }

    // ── Battement ─────────────────────────────────────────────────────────

    /// Appelé par le battement du partage (200 ms) : événements du nœud,
    /// suivi de l'écoute, présence et notifications.
    pub(super) fn social_tick(&mut self, dirty: bool, cx: &mut Context<Self>) {
        let Some(service) = self.node_service() else {
            return;
        };
        self.social.ticks = self.social.ticks.wrapping_add(1);
        for e in service.take_events() {
            match e {
                SyncEvent::ListenInvited(invite) => self.on_listen_invite(invite, cx),
                SyncEvent::Offered(invite) => {
                    self.pending_offer = Some(invite.playlist);
                    self.on_offer(invite, None, cx);
                }
                SyncEvent::ListenCommand { cmd, .. } => self.apply_listen_command(cmd, cx),
                SyncEvent::ListenResync => self.social.resync = true,
                SyncEvent::ListenEnded => {
                    self.social.following = None;
                    self.social.published = None;
                }
                SyncEvent::PlaylistChanged(id) => {
                    self.check_activity(id);
                    self.social.merge_check = true;
                }
                SyncEvent::PlaylistsChanged => {
                    for p in self.sharing.playlists().to_vec() {
                        self.check_activity(p.id);
                    }
                }
                _ => {}
            }
        }
        let node = service.node();
        if dirty || self.social.listen.is_some() {
            let was_host = self.social.listen.as_ref().map(|v| (v.id, v.am_host));
            self.social.listen = node.listening();
            // Main passée à cet appareil : il reprend la file commune.
            if let Some(view) = self.social.listen.clone()
                && view.am_host
                && was_host == Some((view.id, false))
            {
                self.become_host(&view, cx);
            }
        }
        if dirty {
            self.social.friends = node.friends();
            for f in &self.social.friends {
                crate::avatars::update_friend(&f.user, f.avatar.as_deref());
            }
            if let Screen::SharedActivity(id) = self.screen {
                self.social.activity.insert(id, node.activity(&id));
            }
        }
        if let Some(view) = self.social.listen.clone() {
            if view.am_host {
                self.host_publish(&view, cx);
            } else {
                self.guest_follow(&view, cx);
            }
        }
        // Présence et notifications : toutes les secondes suffit.
        if self.social.ticks.is_multiple_of(5) {
            let listening = self.queue.current().and_then(|t| self.enrich(t));
            node.set_presence(
                listening.filter(|_| self.is_playing()),
                self.connected_providers(),
            );
            self.flush_adds();
            self.check_connection(node);
        }
        if dirty {
            cx.notify();
        }
    }

    // ── Actions ───────────────────────────────────────────────────────────

    /// Démarre une session d'écoute et invite ces amis.
    pub(super) fn start_listening(
        &mut self,
        friends: Vec<PublicKey>,
        shared_control: bool,
        playlist: Option<PlaylistId>,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.node_service() else {
            return;
        };
        let title = playlist
            .and_then(|id| self.sharing.playlists().iter().find(|p| p.id == id))
            .map(|p| p.title.clone())
            .or_else(|| self.now_playing().map(|n| n.title))
            .unwrap_or_else(|| t!("listen-title"));
        let rights = if shared_control {
            GuestRights::ALL
        } else {
            GuestRights::HOST_ONLY
        };
        let task = cx.background_executor().spawn(async move {
            let node = service.node();
            let id = service.block_on(node.start_listening(&title, playlist, rights))?;
            let mut offline = 0;
            for f in friends {
                if node.invite_to_listen(f).is_err() {
                    offline += 1;
                }
            }
            Ok::<_, mixtape_sync::Error>((id, offline))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok((_, offline)) => {
                        shell.social.published = None;
                        shell.social.message = (offline > 0)
                            .then(|| (false, t!("listen-invite-offline", count = offline)));
                        if let Some(s) = shell.node_service() {
                            shell.social.listen = s.node().listening();
                        }
                        shell.navigate(Screen::Listen, cx);
                    }
                    Err(e) => shell.social.message = Some((false, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn join_listening(&mut self, invite: ListenInvite, cx: &mut Context<Self>) {
        let Some(service) = self.node_service() else {
            return;
        };
        self.social.toasts.retain(|i| i.session != invite.session);
        let task = cx
            .background_executor()
            .spawn(async move { service.block_on(service.node().join_listening(invite)) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(()) => {
                        shell.social.following = None;
                        if let Some(s) = shell.node_service() {
                            shell.social.listen = s.node().listening();
                        }
                        shell.navigate(Screen::Listen, cx);
                    }
                    Err(e) => shell.social.message = Some((false, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn decline_listening(&mut self, invite: &ListenInvite, cx: &mut Context<Self>) {
        self.social.toasts.retain(|i| i.session != invite.session);
        if let Some(s) = self.node_service() {
            s.node().decline_listen_invite(&invite.session);
        }
        cx.notify();
    }

    pub(super) fn leave_listening(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.node_service() {
            s.node().leave_listening();
            self.social.listen = None;
            self.social.following = None;
            self.social.published = None;
        }
        cx.notify();
    }

    fn copy_listen_link(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.node_service() else { return };
        match s.node().listen_link(LISTEN_LINK_TTL) {
            Ok(link) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
                self.social.message = Some((true, t!("share-copied")));
            }
            Err(e) => self.social.message = Some((false, e.to_string())),
        }
        cx.notify();
    }

    fn vote(&mut self, track: &TrackRef, cx: &mut Context<Self>) {
        let Some(s) = self.node_service() else { return };
        if let Err(e) = s.node().listen_command(Command::Vote(track_key(track))) {
            self.social.message = Some((false, e.to_string()));
        }
        self.social.listen = s.node().listening();
        cx.notify();
    }

    fn undo_activity(&mut self, id: PlaylistId, activity: String, cx: &mut Context<Self>) {
        let Some(s) = self.node_service() else { return };
        match s.node().undo(&id, &activity) {
            Ok(()) => {
                self.social.activity.insert(id, s.node().activity(&id));
            }
            Err(e) => self.social.message = Some((false, e.to_string())),
        }
        cx.notify();
    }

    pub(super) fn open_activity(&mut self, id: PlaylistId, cx: &mut Context<Self>) {
        if let Some(s) = self.node_service() {
            self.social.activity.insert(id, s.node().activity(&id));
        }
        self.social.filter = ActivityFilter::All;
        self.navigate(Screen::SharedActivity(id), cx);
    }

    pub(super) fn open_start_listen(
        &mut self,
        preselect: Option<PublicKey>,
        playlist: Option<PlaylistId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.node_service() {
            self.social.friends = s.node().friends();
        }
        let selected = match preselect {
            Some(u) => vec![u],
            None => self
                .social
                .friends
                .iter()
                .filter(|f| f.online())
                .map(|f| f.user)
                .collect(),
        };
        self.social.message = None;
        self.open_modal(
            Modal::StartListen {
                selected,
                shared_control: false,
                playlist,
            },
            window,
            cx,
        );
    }

    pub(super) fn remove_friend(&mut self, user: PublicKey, cx: &mut Context<Self>) {
        let Some(s) = self.node_service() else { return };
        match s.node().remove_friend(user) {
            Ok(()) => {
                self.social.friends = s.node().friends();
                self.navigate(Screen::Friends, cx);
            }
            Err(e) => self.social.message = Some((false, e.to_string())),
        }
        cx.notify();
    }

    // ── Écran Écoute synchronisée ─────────────────────────────────────────

    pub(super) fn listen_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let message = self
            .social
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text));
        let Some(view) = self.social.listen.clone() else {
            return self.listen_empty(message, cx);
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let playlist_title = view
            .playlist
            .and_then(|id| self.sharing.playlists().iter().find(|p| p.id == id))
            .map(|p| p.title.clone())
            .unwrap_or_else(|| view.title.clone());
        let drift = view.max_drift_ms().unwrap_or(0);
        let (sync_text, sync_tone) = if !view.connected {
            (t!("listen-connecting"), Tone::Warning)
        } else if drift as i64 > DRIFT_BAD_MS {
            (t!("listen-drifting", ms = drift), Tone::Warning)
        } else {
            (t!("listen-synced", ms = drift), Tone::Success)
        };
        let track = view.now.as_ref().map(|s| s.track.0.clone());
        let expected = view.expected_position_ms().unwrap_or(0);
        let duration = track
            .as_ref()
            .and_then(|t| t.duration_ms)
            .map(u64::from)
            .unwrap_or(0);
        let ratio = if duration > 0 {
            (expected as f32 / duration as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let playing = view.now.as_ref().is_some_and(|s| s.playing);
        let can_pause = view.am_host || view.my_rights.pause;
        let can_skip = view.am_host || view.my_rights.skip;

        let cover: AnyElement = match &track {
            Some(t) => self.track_cover(t, 200.0, 16.0).into_any_element(),
            None => Cover::new("♪", c.accent)
                .size(px(200.0))
                .radius(px(16.0))
                .into_any_element(),
        };
        let progress = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(mono(format_duration(expected), cx))
            .child(
                div()
                    .flex_1()
                    .h(px(5.0))
                    .rounded(px(3.0))
                    .bg(c.text_primary.alpha(0.12))
                    .child(
                        div()
                            .h_full()
                            .rounded(px(3.0))
                            .bg(c.accent.hsla())
                            .w(relative(ratio)),
                    ),
            )
            .child(mono(format_duration(duration), cx));
        let controls = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .id("listen-play")
                    .size(px(52.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(c.text_primary.hsla())
                    .text_color(c.surface.hsla())
                    .when(!can_pause, |d| d.opacity(0.4))
                    .when(can_pause, |d| d.cursor_pointer())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.social.listen.as_ref().is_some_and(|v| v.am_host) {
                            this.toggle_play(cx);
                        } else {
                            let cmd = if playing {
                                Command::Pause
                            } else {
                                Command::Resume
                            };
                            this.listen_intercept(cmd, cx);
                        }
                    }))
                    .child(
                        mixtape_ui::components::Icon::new(if playing {
                            IconName::Pause
                        } else {
                            IconName::Play
                        })
                        .size(px(22.0))
                        .color(c.surface.hsla()),
                    ),
            )
            .child(
                div()
                    .id("listen-skip")
                    .size(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(c.text_primary.alpha(0.12))
                    .when(!can_skip, |d| d.opacity(0.4))
                    .when(can_skip, |d| d.cursor_pointer())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.social.listen.as_ref().is_some_and(|v| v.am_host) {
                            this.next(cx);
                        } else {
                            this.listen_intercept(Command::Skip, cx);
                        }
                    }))
                    .child(
                        mixtape_ui::components::Icon::new(IconName::Next)
                            .size(px(16.0))
                            .color(c.text_primary.hsla()),
                    ),
            )
            .child(
                div()
                    .ml(px(6.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(if view.am_host {
                        t!("listen-you-host")
                    } else if view.my_rights.pause || view.my_rights.skip {
                        t!("listen-shared-control")
                    } else {
                        t!("listen-host-drives")
                    }),
            );
        let hero = card(cx)
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(28.0))
            .p(px(28.0))
            .child(cover)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .flex_1()
                    .min_w(px(280.0))
                    .child(
                        div().flex().child(
                            div()
                                .flex()
                                .items_center()
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(13.0))
                                .bg(tone_color(sync_tone, cx).opacity(0.1))
                                .child(
                                    dot_label(sync_text, sync_tone, cx)
                                        .font_weight(FontWeight::MEDIUM),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::BOLD)
                                    .truncate()
                                    .child(
                                        track
                                            .as_ref()
                                            .map(track_title)
                                            .unwrap_or_else(|| t!("listen-waiting")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(
                                        track
                                            .as_ref()
                                            .and_then(|t| t.artist.clone())
                                            .unwrap_or_default(),
                                    ),
                            ),
                    )
                    .child(progress)
                    .child(controls),
            );

        let rows = view.participants.iter().map(|p| {
            let name = person(p.pseudo.as_deref(), &p.user);
            let (status, tone) = status_text(p.status);
            let service = p.provider.as_deref().and_then(provider_of);
            let service_line = match service {
                Some(s) if p.substitute => t!("listen-substitute", service = provider_name(s)),
                Some(s) => provider_name(s),
                None => String::new(),
            };
            let user = p.user;
            let drifted = p.status == ListenStatus::Drifted
                || p.offset_ms.is_some_and(|o| o.abs() > DRIFT_BAD_MS);
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(14.0))
                .py(px(12.0))
                .rounded(px(12.0))
                .bg(c.surface.alpha(0.6))
                .child(Avatar::new(peer_for(&name, &p.user, None)).diameter(36.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if p.is_me {
                                    t!("share-you", name = name.clone())
                                } else {
                                    name.clone()
                                })
                                .when(p.is_host, |d| {
                                    d.child(Badge::new(t!("listen-host")).tone(Tone::Info))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .children(service.map(icons::service_icon))
                                .child(service_line),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(view.am_host && drifted && !p.is_me, |d| {
                            d.child(
                                Button::new(SharedString::from(format!("resync-{}", p.user)))
                                    .label(t!("listen-resync"))
                                    .icon(IconName::Resync)
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(s) = this.node_service() {
                                            s.node().resync(user);
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        // Passage de main en un clic : l'invité devient l'hôte.
                        .when(view.am_host && !p.is_me, |d| {
                            let label_name = name.clone();
                            d.child(
                                Button::new(SharedString::from(format!("make-host-{}", p.user)))
                                    .label(t!("listen-make-host"))
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.transfer_host(user, label_name.clone(), cx);
                                    })),
                            )
                        })
                        .child(dot_label(status, tone, cx))
                        .child(mono(offset_text(p.offset_ms), cx).w(px(56.0)).text_right()),
                )
        });
        let participants = card(cx)
            .gap(px(10.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        heading(t!("listen-participants", count = view.participants.len()))
                            .text_size(px(14.0)),
                    )
                    .when(view.am_host, |d| {
                        d.child(
                            Button::new("listen-invite")
                                .label(t!("listen-invite"))
                                .icon(IconName::Link)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| this.copy_listen_link(cx))),
                        )
                    }),
            )
            .children(rows);

        let can_vote = view.am_host || view.my_rights.add;
        let upcoming = card(cx)
            .gap(px(6.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pb(px(6.0))
                    .child(heading(t!("listen-upcoming")).text_size(px(14.0)))
                    .child(note(t!("listen-vote"), cx)),
            )
            .when(view.upcoming.is_empty(), |d| {
                d.child(note(t!("listen-upcoming-empty"), cx))
            })
            .children(view.upcoming.iter().enumerate().map(|(i, u)| {
                let t = u.track.clone();
                let active = u.voted_by_me;
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(48.0))
                    .child(self.track_cover(&u.track, 36.0, 6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(track_title(&u.track)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(u.track.artist.clone().unwrap_or_default()),
                            ),
                    )
                    .child(
                        div()
                            .id(("listen-vote", i))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(14.0))
                            .text_size(px(12.0))
                            .bg(if active {
                                c.accent.alpha(0.12)
                            } else {
                                c.text_primary.alpha(0.06)
                            })
                            .text_color(if active {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })
                            .when(can_vote, |d| d.cursor_pointer())
                            .on_click(cx.listener(move |this, _, _, cx| this.vote(&t, cx)))
                            .child(
                                mixtape_ui::components::Icon::new(IconName::Heart)
                                    .size(px(12.0))
                                    .color(if active {
                                        c.accent.hsla()
                                    } else {
                                        c.text_secondary.hsla()
                                    }),
                            )
                            .child(u.votes.to_string()),
                    )
            }));

        let setting_row = |label: String, value: String, cx: &App| {
            div()
                .flex()
                .justify_between()
                .text_size(px(13.0))
                .text_color(cx.theme().colors.text_secondary.hsla())
                .child(label)
                .child(
                    div()
                        .text_color(cx.theme().colors.text_secondary.hsla())
                        .child(value),
                )
        };
        let shared = view.rights.pause && view.rights.skip;
        let settings_card = card(cx)
            .gap(px(10.0))
            .p(px(18.0))
            .child(heading(t!("listen-settings")).text_size(px(14.0)))
            .child(if view.am_host {
                div()
                    .id("listen-control")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.node_service() {
                            s.node().set_listen_rights(if shared {
                                GuestRights::HOST_ONLY
                            } else {
                                GuestRights::ALL
                            });
                        }
                        cx.notify();
                    }))
                    .child(setting_row(
                        t!("listen-who-controls"),
                        if shared {
                            t!("listen-control-all")
                        } else {
                            t!("listen-control-host")
                        },
                        cx,
                    ))
                    .into_any_element()
            } else {
                setting_row(
                    t!("listen-who-controls"),
                    if shared {
                        t!("listen-control-all")
                    } else {
                        t!("listen-control-host")
                    },
                    cx,
                )
                .into_any_element()
            })
            .child(setting_row(
                t!("listen-missing"),
                t!("listen-missing-equivalent"),
                cx,
            ))
            .child(
                Button::new("listen-leave")
                    .label(if view.am_host {
                        t!("listen-end")
                    } else {
                        t!("listen-leave")
                    })
                    .variant(ButtonVariant::Danger)
                    .full_width()
                    .on_click(cx.listener(|this, _, _, cx| this.leave_listening(cx))),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(crumbs(
                vec![t!("crumb-playlists"), playlist_title, t!("listen-title")],
                cx,
            ))
            .children(message)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(20.0))
                            .flex_grow(1.0)
                            .flex_basis(px(520.0))
                            .min_w_0()
                            .child(hero)
                            .child(participants),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .flex_basis(px(300.0))
                            .min_w(px(280.0))
                            .child(upcoming)
                            .child(settings_card),
                    ),
            )
            .into_any_element()
    }

    fn listen_empty(&self, message: Option<Banner>, cx: &mut Context<Self>) -> AnyElement {
        let invites = self
            .node_service()
            .map(|s| s.node().listen_invites())
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(760.0))
            .child(crumbs(vec![t!("listen-title")], cx))
            .children(message)
            .child(
                EmptyState::new(IconName::Headphones, t!("listen-none-title"))
                    .body(t!("listen-none-body"))
                    .action(
                        Button::new("listen-start")
                            .label(t!("listen-start"))
                            .icon(IconName::Users)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_start_listen(None, None, window, cx)
                            })),
                    ),
            )
            .children(invites.into_iter().enumerate().map(|(i, inv)| {
                let name = inv
                    .host_pseudo
                    .clone()
                    .unwrap_or_else(|| inv.host_user.fmt_short().to_string());
                let join = inv.clone();
                let decline = inv.clone();
                card(cx)
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(Avatar::new(peer_for(&name, &inv.host_user, Some(true))).diameter(36.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t!("notif-listen-title", name = name)),
                            )
                            .child(note(t!("notif-listen-body", title = inv.title.clone()), cx)),
                    )
                    .child(
                        Button::new(("inv-join", i))
                            .label(t!("invite-join"))
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.join_listening(join.clone(), cx)
                            })),
                    )
                    .child(
                        Button::new(("inv-ignore", i))
                            .label(t!("notif-ignore"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.decline_listening(&decline, cx)
                            })),
                    )
            }))
            .into_any_element()
    }

    // ── Écran Activité de la playlist ─────────────────────────────────────

    pub(super) fn activity_page(&self, id: PlaylistId, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self
            .sharing
            .playlists()
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            return EmptyState::new(IconName::Users, t!("shared-missing")).into_any_element();
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let me = self.node_service().map(|s| s.node().identity().user());
        let can_edit = view.my_role.is_some_and(Role::can_edit);
        let items: Vec<Activity> = self
            .social
            .activity
            .get(&id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| match self.social.filter {
                ActivityFilter::All => true,
                ActivityFilter::Adds => matches!(a.kind, ActivityKind::Added(_)),
                ActivityFilter::Removes => matches!(a.kind, ActivityKind::Removed(_)),
                ActivityFilter::Listens => matches!(a.kind, ActivityKind::ListenedTogether { .. }),
                ActivityFilter::Members => matches!(
                    a.kind,
                    ActivityKind::Joined
                        | ActivityKind::RoleChanged { .. }
                        | ActivityKind::Created
                        | ActivityKind::OwnerChanged { .. }
                        | ActivityKind::LinksRevoked
                ),
            })
            .collect();

        let chip = |i: usize, label: String, f: ActivityFilter, cx: &mut Context<Self>| {
            let on = self.social.filter == f;
            let c = cx.theme().colors.clone();
            div()
                .id(("act-filter", i))
                .h(px(30.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .rounded(px(15.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .border_1()
                .cursor_pointer()
                .when(on, |d| {
                    d.border_color(c.accent.alpha(0.4))
                        .bg(c.accent.alpha(0.1))
                        .text_color(c.accent.hsla())
                })
                .when(!on, |d| {
                    d.border_color(c.text_primary.alpha(0.1))
                        .text_color(c.text_secondary.hsla())
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.social.filter = f;
                    cx.notify();
                }))
                .child(label)
        };
        let chips = div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .pb(px(16.0))
            .child(chip(0, t!("activity-all"), ActivityFilter::All, cx))
            .child(chip(1, t!("activity-adds"), ActivityFilter::Adds, cx))
            .child(chip(2, t!("activity-removes"), ActivityFilter::Removes, cx))
            .child(chip(3, t!("activity-listens"), ActivityFilter::Listens, cx))
            .child(chip(4, t!("activity-members"), ActivityFilter::Members, cx));

        let mut feed = card(cx).gap(px(0.0)).px(px(22.0)).py(px(18.0)).child(chips);
        if items.is_empty() {
            feed = feed.child(note(t!("activity-empty"), cx));
        }
        let mut last_day = String::new();
        for (n, a) in items.iter().enumerate() {
            let day = day_label(a.at_ms);
            if day != last_day {
                feed = feed.child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .pt(px(if n == 0 { 0.0 } else { 22.0 }))
                        .pb(px(8.0))
                        .child(day.to_uppercase()),
                );
                last_day = day;
            }
            feed = feed.child(self.activity_row(id, a, me, can_edit, n, cx));
        }

        let counts = {
            let mut m: HashMap<[u8; 32], usize> = HashMap::new();
            for t in &view.tracks {
                if let Some(u) = t.added_by {
                    *m.entry(*u.as_bytes()).or_default() += 1;
                }
            }
            m
        };
        let friends = &self.social.friends;
        let members = view.members.iter().map(|m| {
            let name = person(m.pseudo.as_deref(), &m.user);
            let mine = Some(m.user) == me;
            let friend = friends.iter().find(|f| f.user == m.user);
            let status = if mine || m.role == Role::Owner {
                super::widgets::role_name(m.role)
            } else if friend.is_some_and(Friend::online) {
                t!("net-online")
            } else {
                t!("net-offline")
            };
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(Avatar::new(peer_for(&name, &m.user, None)).diameter(32.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(if mine {
                                    t!("activity-you-suffix", name = name.clone())
                                } else {
                                    name.clone()
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(status),
                        ),
                )
                .child(
                    mono(
                        counts
                            .get(m.user.as_bytes())
                            .copied()
                            .unwrap_or(0)
                            .to_string(),
                        cx,
                    )
                    .text_size(px(12.0)),
                )
        });
        let aside = card(cx)
            .gap(px(14.0))
            .p(px(18.0))
            .child(heading(t!("share-members", count = view.members.len())).text_size(px(14.0)))
            .children(members)
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("activity-adds-by")),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(crumbs(
                vec![
                    t!("crumb-playlists"),
                    view.title.clone(),
                    t!("activity-title"),
                ],
                cx,
            ))
            .children(
                self.social.message.clone().map(|(ok, text)| {
                    Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("activity-title")),
                    )
                    .child(
                        div()
                            .max_w(px(620.0))
                            .text_size(px(14.0))
                            .line_height(relative(1.55))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("activity-intro")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0))
                    .child(feed.flex_grow(1.0).flex_basis(px(560.0)).min_w_0())
                    .child(aside.flex_basis(px(280.0)).min_w(px(260.0))),
            )
            .into_any_element()
    }

    fn activity_row(
        &self,
        id: PlaylistId,
        a: &Activity,
        me: Option<PublicKey>,
        can_edit: bool,
        n: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = cx.theme().colors.clone();
        let mine = Some(a.author) == me;
        let name = if mine {
            t!("activity-you")
        } else {
            person(a.author_pseudo.as_deref(), &a.author)
        };
        let bold = |s: String| div().font_weight(FontWeight::SEMIBOLD).child(s);
        let plain = |s: String| div().child(s);
        let mut sentence = div()
            .flex()
            .flex_wrap()
            .gap(px(4.0))
            .text_size(px(13.0))
            .line_height(relative(1.5))
            .child(bold(name.clone()));
        let mut detail: Option<AnyElement> = None;
        let mut chips: Vec<AnyElement> = Vec::new();
        match &a.kind {
            ActivityKind::Created => {
                sentence = sentence.child(plain(t!("activity-created", you = mine.to_string())))
            }
            ActivityKind::Joined => {
                sentence = sentence.child(plain(t!("activity-joined", you = mine.to_string())))
            }
            ActivityKind::RoleChanged { user, pseudo, role } => {
                let target = person(pseudo.as_deref(), user);
                sentence = sentence.child(plain(match role {
                    Some(r) => t!(
                        "activity-role",
                        name = target,
                        role = super::widgets::role_name(*r)
                    ),
                    None => t!("activity-revoked", name = target),
                }));
            }
            ActivityKind::Added(tracks) => {
                sentence = sentence.child(plain(if tracks.len() == 1 {
                    t!("activity-added-one", you = mine.to_string())
                } else {
                    t!(
                        "activity-added",
                        count = tracks.len(),
                        you = mine.to_string()
                    )
                }));
                chips = tracks
                    .iter()
                    .take(4)
                    .map(|t| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .pl(px(6.0))
                            .pr(px(12.0))
                            .py(px(6.0))
                            .rounded(px(10.0))
                            .bg(c.surface.alpha(0.6))
                            .child(self.track_cover(t, 32.0, 6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(track_title(t)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(t.artist.clone().unwrap_or_default()),
                                    ),
                            )
                            .into_any_element()
                    })
                    .collect();
            }
            ActivityKind::Removed(tracks) => {
                sentence = sentence
                    .child(plain(t!("activity-removed", you = mine.to_string())))
                    .child(bold(
                        tracks
                            .iter()
                            .map(track_title)
                            .collect::<Vec<_>>()
                            .join(", "),
                    ));
            }
            ActivityKind::Moved { track, to, .. } => {
                sentence = sentence
                    .child(plain(t!("activity-moved", you = mine.to_string())))
                    .child(bold(track_title(track)))
                    .child(plain(if *to == 0 {
                        t!("activity-moved-first")
                    } else {
                        t!("activity-moved-to", position = to + 1)
                    }));
            }
            ActivityKind::Renamed { old, new } => {
                sentence = sentence
                    .child(plain(t!("activity-renamed", you = mine.to_string())))
                    .child(bold(new.clone()));
                detail =
                    Some(note(t!("activity-old-name", name = old.clone()), cx).into_any_element());
            }
            ActivityKind::DescriptionChanged => {
                sentence = sentence.child(plain(t!("activity-description", you = mine.to_string())))
            }
            ActivityKind::OwnerChanged { to, pseudo } => {
                sentence = sentence.child(plain(t!(
                    "activity-owner",
                    name = person(pseudo.as_deref(), to)
                )))
            }
            ActivityKind::LinksRevoked => {
                sentence = sentence.child(plain(t!("activity-links-revoked")))
            }
            ActivityKind::ListenedTogether { title, minutes } => {
                sentence = sentence
                    .child(plain(t!("activity-listened")))
                    .child(bold(title.clone()))
                    .child(plain(t!("activity-with-you")));
                detail = Some(
                    note(t!("activity-listen-detail", minutes = *minutes), cx).into_any_element(),
                );
            }
        }
        let undo = a.undo.is_some() && can_edit;
        let activity_id = a.id.clone();
        div()
            .flex()
            .gap(px(14.0))
            .py(px(14.0))
            .border_t_1()
            .border_color(c.text_primary.alpha(0.05))
            .child(
                Avatar::new(peer_for(
                    &person(a.author_pseudo.as_deref(), &a.author),
                    &a.author,
                    None,
                ))
                .diameter(32.0),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(12.0))
                            .child(sentence)
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(clock(a.at_ms)),
                            ),
                    )
                    .children(chips)
                    .children(detail),
            )
            .when(undo, |d| {
                d.child(
                    Button::new(("act-undo", n))
                        .label(t!("activity-undo"))
                        .icon(IconName::Undo)
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.undo_activity(id, activity_id.clone(), cx)
                        })),
                )
            })
    }

    // ── Écrans Amis et Fiche ami ──────────────────────────────────────────

    pub(super) fn friends_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let friends = self.social.friends.clone();
        let list: AnyElement = if friends.is_empty() {
            EmptyState::new(IconName::Friends, t!("friends-empty-title"))
                .body(t!("friends-empty-body"))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.0))
                .children(friends.iter().enumerate().map(|(i, f)| {
                    let name = person(f.pseudo.as_deref(), &f.user);
                    let user = f.user;
                    let status = match &f.listening {
                        Some(t) if f.online() => t!("friend-listening", title = track_title(t)),
                        _ if f.online() => t!("net-online"),
                        _ => t!("net-offline"),
                    };
                    let hover = c.text_primary.alpha(0.04);
                    card(cx)
                        .id(("friend-card", i))
                        .w(px(260.0))
                        .flex_row()
                        .items_center()
                        .gap(px(12.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(Screen::Friend(user), cx)
                        }))
                        .child(
                            Avatar::new(peer_for(&name, &f.user, Some(f.online()))).diameter(40.0),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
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
                                        .truncate()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(status),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("friend-common", count = f.playlists.len())),
                                ),
                        )
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .text_size(px(28.0))
                    .font_weight(FontWeight::BOLD)
                    .child(t!("nav-friends")),
            )
            .child(note(t!("friends-intro"), cx))
            .child(list)
            .into_any_element()
    }

    pub(super) fn friend_page(&self, user: PublicKey, cx: &mut Context<Self>) -> AnyElement {
        let Some(f) = self.social.friends.iter().find(|f| f.user == user).cloned() else {
            return div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(crumbs(vec![t!("nav-friends")], cx))
                .child(EmptyState::new(IconName::Friends, t!("friend-missing")))
                .into_any_element();
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let name = person(f.pseudo.as_deref(), &f.user);
        let me = self.node_service().map(|s| s.node().identity().user());
        let online = f.online();
        let week_ms = 7 * 24 * 3600 * 1000;
        let now = now_ms();
        // Titres en commun : ses ajouts que j'ai aussi ajoutés quelque part.
        let mine: HashSet<String> = self
            .sharing
            .playlists()
            .iter()
            .flat_map(|p| p.tracks.iter())
            .filter(|t| t.added_by.is_some() && t.added_by == me)
            .map(|t| track_key(&t.track))
            .collect();
        let theirs: HashSet<String> = f.added.iter().map(|a| track_key(&a.track)).collect();
        let common_pct = if theirs.is_empty() {
            0
        } else {
            theirs.intersection(&mine).count() * 100 / theirs.len()
        };

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(24.0))
            .child(Avatar::new(peer_for(&name, &f.user, Some(online))).diameter(112.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .flex_1()
                    .min_w(px(260.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(name.clone()),
                            )
                            .child(dot_label(
                                if online {
                                    t!("net-online")
                                } else {
                                    t!("net-offline")
                                },
                                if online { Tone::Success } else { Tone::Neutral },
                                cx,
                            )),
                    )
                    .children(f.listening.as_ref().filter(|_| online).map(|t| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(
                                mixtape_ui::components::Icon::new(IconName::Headphones)
                                    .size(px(14.0))
                                    .color(c.accent.hsla()),
                            )
                            .child(t!(
                                "friend-now",
                                title = track_title(t),
                                artist = t.artist.clone().unwrap_or_default()
                            ))
                    }))
                    .child(div().flex().gap(px(8.0)).children(
                        f.providers.iter().filter_map(|p| provider_of(p)).map(|p| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(13.0))
                                .bg(c.text_primary.alpha(0.06))
                                .text_size(px(12.0))
                                .child(icons::service_icon(p))
                                .child(provider_name(p))
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(10.0))
                            .pt(px(4.0))
                            .child(
                                Button::new("friend-listen")
                                    .label(t!("friend-listen-with", name = name.clone()))
                                    .icon(IconName::Headphones)
                                    .disabled(!online)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_start_listen(Some(user), None, window, cx)
                                    })),
                            )
                            .child(
                                Button::new("friend-invite")
                                    .label(t!("friend-invite-playlist"))
                                    .icon(IconName::UserPlus)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_modal(
                                            Modal::InviteToPlaylist { user },
                                            window,
                                            cx,
                                        )
                                    })),
                            ),
                    ),
            );

        let stat = |value: String, label: String, cx: &App| {
            card(cx)
                .gap(px(4.0))
                .p(px(18.0))
                .flex_1()
                .min_w(px(160.0))
                .child(
                    div()
                        .text_size(px(26.0))
                        .font_weight(FontWeight::BOLD)
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(cx.theme().colors.text_secondary.hsla())
                        .child(label),
                )
        };
        let stats = div()
            .flex()
            .flex_wrap()
            .gap(px(14.0))
            .child(stat(
                f.playlists.len().to_string(),
                t!("friend-stat-playlists"),
                cx,
            ))
            .child(stat(
                f.added.len().to_string(),
                t!("friend-stat-added", name = name.clone()),
                cx,
            ))
            .child(stat(
                format!("{common_pct} %"),
                t!("friend-stat-common"),
                cx,
            ))
            .child(stat(
                f.listens_this_week.to_string(),
                t!("friend-stat-listens"),
                cx,
            ));

        let playlists = card(cx)
            .gap(px(12.0))
            .p(px(18.0))
            .child(heading(t!("friend-playlists")).text_size(px(14.0)))
            .child(div().flex().flex_wrap().gap(px(12.0)).children(
                f.playlists.iter().enumerate().map(|(i, p)| {
                    let id = p.id;
                    let (mono_text, color) =
                        crate::library::placeholder(&p.title, &p.id.to_string());
                    let peers: Vec<Peer> = p
                        .members
                        .iter()
                        .map(|(u, ps)| peer_for(&person(ps.as_deref(), u), u, None))
                        .collect();
                    let hover = c.text_primary.alpha(0.05);
                    div()
                        .id(("friend-pl", i))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .w(px(250.0))
                        .p(px(10.0))
                        .rounded(px(12.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.navigate(Screen::Shared(id), cx)
                            }),
                        )
                        .child(
                            Cover::new(mono_text, color)
                                .size(px(48.0))
                                .radius(px(8.0))
                                .image(self.playlist_cover_image(&id)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(p.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(c.text_secondary.hsla())
                                                .child(t!("friend-tracks", count = p.track_count)),
                                        )
                                        .child(
                                            mixtape_ui::components::PresenceStack::new(peers)
                                                .max(4),
                                        ),
                                ),
                        )
                }),
            ));

        let recent: Vec<_> = f
            .added
            .iter()
            .filter(|a| now.saturating_sub(a.at_ms) < week_ms)
            .take(8)
            .cloned()
            .collect();
        let adds = card(cx)
            .gap(px(4.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pb(px(6.0))
                    .child(heading(t!("friend-recent", name = name.clone())).text_size(px(14.0)))
                    .child(note(t!("friend-recent-window"), cx)),
            )
            .when(recent.is_empty(), |d| {
                d.child(note(t!("friend-recent-empty"), cx))
            })
            .children(recent.iter().enumerate().map(|(i, a)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(52.0))
                    .child(
                        div()
                            .w(px(20.0))
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child((i + 1).to_string()),
                    )
                    .child(self.track_cover(&a.track, 36.0, 6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(track_title(&a.track)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(format!(
                                        "{} · {}",
                                        a.track.artist.clone().unwrap_or_default(),
                                        a.playlist_title
                                    )),
                            ),
                    )
                    .child(mono(
                        a.track
                            .duration_ms
                            .map(|d| format_duration(u64::from(d)))
                            .unwrap_or_default(),
                        cx,
                    ))
            }));

        let danger = card(cx)
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(16.0))
            .p(px(18.0))
            .border_color(c.danger.alpha(0.25))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .flex_1()
                    .min_w(px(240.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("friend-remove-title", name = name.clone())),
                    )
                    .child(note(t!("friend-remove-body"), cx)),
            )
            .child(
                Button::new("friend-remove")
                    .label(t!("friend-remove"))
                    .variant(ButtonVariant::Danger)
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_friend(user, cx))),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(crumbs(vec![t!("nav-friends"), name], cx))
            .children(
                self.social.message.clone().map(|(ok, text)| {
                    Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
                }),
            )
            .child(header)
            .child(stats)
            .child(playlists)
            .child(adds)
            .child(danger)
            .into_any_element()
    }

    // ── Dialogues ─────────────────────────────────────────────────────────

    pub(super) fn social_modal_event(
        &mut self,
        modal: Modal,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (modal, ev) {
            (
                Modal::StartListen {
                    mut selected,
                    shared_control,
                    playlist,
                },
                Event::Toggle(i),
            ) => {
                if let Some(f) = self.social.friends.get(i) {
                    match selected.iter().position(|u| *u == f.user) {
                        Some(p) => {
                            selected.remove(p);
                        }
                        None => selected.push(f.user),
                    }
                }
                self.modal = Some(Modal::StartListen {
                    selected,
                    shared_control,
                    playlist,
                });
            }
            (
                Modal::StartListen {
                    selected, playlist, ..
                },
                Event::Set(shared_control),
            ) => {
                self.modal = Some(Modal::StartListen {
                    selected,
                    shared_control,
                    playlist,
                });
            }
            (
                Modal::StartListen {
                    selected,
                    shared_control,
                    playlist,
                },
                Event::Confirm,
            ) => {
                self.close_overlays(window, cx);
                self.start_listening(selected, shared_control, playlist, cx);
            }
            (Modal::InviteToPlaylist { .. }, Event::Pick(i)) => {
                let owned: Vec<PlaylistId> = self
                    .sharing
                    .playlists()
                    .iter()
                    .filter(|p| p.my_role == Some(Role::Owner))
                    .map(|p| p.id)
                    .collect();
                if let Some(id) = owned.get(i).copied() {
                    self.open_share_link(id, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn social_dialog(
        &self,
        modal: &Modal,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let c = cx.theme().colors.clone();
        match modal {
            Modal::StartListen {
                selected,
                shared_control,
                ..
            } => {
                let count = selected.len();
                let rows = self.social.friends.iter().enumerate().map(|(i, f)| {
                    let name = person(f.pseudo.as_deref(), &f.user);
                    let on_sel = selected.contains(&f.user);
                    let (status, tone) = match f.link {
                        Some(LinkKind::Direct) => (t!("net-online"), Tone::Success),
                        Some(LinkKind::Relay) => (t!("listen-via-relay"), Tone::Warning),
                        _ => (t!("net-offline"), Tone::Neutral),
                    };
                    let online = is_online(f.link);
                    div()
                        .id(("listen-friend", i))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if on_sel {
                            c.accent.alpha(0.4)
                        } else {
                            c.text_primary.alpha(0.08)
                        })
                        .when(on_sel, |d| d.bg(c.accent.alpha(0.06)))
                        .when(!online, |d| d.opacity(0.5))
                        .when(online, |d| {
                            d.cursor_pointer().on_click(on(Event::Toggle(i)))
                        })
                        .child(Avatar::new(peer_for(&name, &f.user, Some(online))).diameter(32.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(name),
                        )
                        .child(dot_label(status, tone, cx))
                        .child(
                            div()
                                .size(px(18.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(if on_sel {
                                    c.accent.hsla()
                                } else {
                                    c.text_primary.alpha(0.25)
                                })
                                .when(on_sel, |d| d.bg(c.accent.hsla()))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(on_sel, |d| {
                                    d.child(
                                        mixtape_ui::components::Icon::new(IconName::Check)
                                            .size(px(12.0))
                                            .color(c.surface.hsla()),
                                    )
                                }),
                        )
                });
                Some(
                    DialogFrame::new("dlg-start-listen")
                        .title(t!("listen-together"))
                        .subtitle(t!("listen-together-body"))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_secondary.hsla())
                                .child(t!("listen-start-eyebrow").to_uppercase()),
                        )
                        .when(self.social.friends.is_empty(), |d| {
                            d.child(note(t!("listen-no-friends"), cx))
                        })
                        .child(div().flex().flex_col().gap(px(8.0)).children(rows))
                        .child(
                            Switch::new("listen-shared", *shared_control)
                                .label(t!("listen-shared-switch"))
                                .on_click(on(Event::Set(!*shared_control))),
                        )
                        .footer(
                            Button::new("listen-cancel")
                                .label(t!("dialog-cancel"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .footer(
                            Button::new("listen-go")
                                .label(if count == 0 {
                                    t!("listen-start-alone")
                                } else {
                                    t!("listen-start-with", count = count)
                                })
                                .icon(IconName::Headphones)
                                .on_click(on(Event::Confirm)),
                        )
                        .into_any_element(),
                )
            }
            Modal::InviteToPlaylist { user } => {
                let name = self
                    .social
                    .friends
                    .iter()
                    .find(|f| f.user == *user)
                    .map(|f| person(f.pseudo.as_deref(), &f.user))
                    .unwrap_or_default();
                let owned: Vec<_> = self
                    .sharing
                    .playlists()
                    .iter()
                    .filter(|p| p.my_role == Some(Role::Owner))
                    .cloned()
                    .collect();
                Some(
                    DialogFrame::new("dlg-invite-playlist")
                        .title(t!("friend-invite-title", name = name))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(note(t!("friend-invite-body"), cx))
                        .when(owned.is_empty(), |d| {
                            d.child(note(t!("friend-invite-none"), cx))
                        })
                        .child(div().flex().flex_col().gap(px(4.0)).children(
                            owned.iter().enumerate().map(|(i, p)| {
                                let (mono_text, color) = playlist_cover(p);
                                let hover = c.text_primary.alpha(0.05);
                                div()
                                    .id(("invite-pl", i))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .p(px(8.0))
                                    .rounded(px(10.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .on_click(on(Event::Pick(i)))
                                    .child(
                                        Cover::new(mono_text, color)
                                            .size(px(40.0))
                                            .radius(px(8.0))
                                            .image(self.playlist_cover_image(&p.id)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(14.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(p.title.clone()),
                                            )
                                            .child(note(
                                                t!("friend-tracks", count = p.tracks.len()),
                                                cx,
                                            )),
                                    )
                            }),
                        ))
                        .footer(
                            Button::new("invite-pl-close")
                                .label(t!("dialog-close"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    /// Invitations à écouter, en bas à droite de la fenêtre.
    pub(super) fn toast_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.social.toasts.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let c = theme.colors.clone();
        Some(
            div()
                .absolute()
                .right(px(24.0))
                .bottom(px(108.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .w(px(360.0))
                .children(self.social.toasts.iter().enumerate().map(|(i, inv)| {
                    let name = inv
                        .host_pseudo
                        .clone()
                        .unwrap_or_else(|| inv.host_user.fmt_short().to_string());
                    let join = inv.clone();
                    let decline = inv.clone();
                    div()
                        .flex()
                        .gap(px(12.0))
                        .p(px(14.0))
                        .rounded(px(14.0))
                        .bg(c.surface_raised.hsla())
                        .border_1()
                        .border_color(c.text_primary.alpha(0.1))
                        .shadow_lg()
                        .child(
                            Avatar::new(peer_for(&name, &inv.host_user, Some(true))).diameter(36.0),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t!("notif-listen-title", name = name)),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("notif-listen-body", title = inv.title.clone())),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.0))
                                        .pt(px(2.0))
                                        .child(
                                            Button::new(("toast-join", i))
                                                .label(t!("invite-join"))
                                                .size(ButtonSize::Small)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.join_listening(join.clone(), cx)
                                                })),
                                        )
                                        .child(
                                            Button::new(("toast-ignore", i))
                                                .label(t!("notif-ignore"))
                                                .size(ButtonSize::Small)
                                                .variant(ButtonVariant::Ghost)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.decline_listening(&decline, cx)
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            IconButton::new(
                                ("toast-close", i),
                                IconName::Close,
                                t!("dialog-close"),
                            )
                            .size(px(24.0), px(12.0))
                            .on_click(cx.listener({
                                let session = inv.session;
                                move |this, _, _, cx| {
                                    this.social.toasts.retain(|t| t.session != session);
                                    cx.notify();
                                }
                            })),
                        )
                }))
                .into_any_element(),
        )
    }

    // ── Réglages › Notifications ──────────────────────────────────────────

    pub(super) fn notifications_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let n = self.settings.notifications.clone();
        let row = |i: usize, on: bool, label: String, desc: String, cx: &mut Context<Self>| {
            Switch::new(("notif-pref", i), on)
                .label(label)
                .description(desc)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let p = &mut this.settings.notifications;
                    match i {
                        0 => p.friend_joined = !p.friend_joined,
                        1 => p.new_tracks = !p.new_tracks,
                        2 => p.listen_invites = !p.listen_invites,
                        3 => p.conflicts = !p.conflicts,
                        4 => p.connection_lost = !p.connection_lost,
                        _ => p.quiet_while_playing = !p.quiet_while_playing,
                    }
                    this.persist_settings();
                    cx.notify();
                }))
        };
        let prefs = card(cx)
            .flex_1()
            .min_w(px(340.0))
            .child(heading(t!("notif-when")))
            .child(row(
                0,
                n.friend_joined,
                t!("notif-pref-joined"),
                t!("notif-pref-joined-desc"),
                cx,
            ))
            .child(row(
                1,
                n.new_tracks,
                t!("notif-pref-added"),
                t!("notif-pref-added-desc"),
                cx,
            ))
            .child(row(
                2,
                n.listen_invites,
                t!("notif-pref-listen"),
                t!("notif-pref-listen-desc"),
                cx,
            ))
            .child(row(
                3,
                n.conflicts,
                t!("notif-pref-conflict"),
                t!("notif-pref-conflict-desc"),
                cx,
            ))
            .child(row(
                4,
                n.connection_lost,
                t!("notif-pref-offline"),
                t!("notif-pref-offline-desc"),
                cx,
            ))
            .child(row(
                5,
                n.quiet_while_playing,
                t!("notif-pref-quiet"),
                t!("notif-pref-quiet-desc"),
                cx,
            ));
        let recent = &self.social.recent;
        let preview = card(cx)
            .flex_1()
            .min_w(px(340.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading(t!("notif-preview")))
                    .child(note(t!("notif-preview-count", count = recent.len()), cx)),
            )
            .when(recent.is_empty(), |d| {
                d.child(note(t!("notif-preview-empty"), cx))
            })
            .children(recent.iter().map(|s| {
                let avatar: AnyElement = match &s.who {
                    Some((name, key)) => Avatar::new(peer_for(name, key, None))
                        .diameter(32.0)
                        .into_any_element(),
                    None => div()
                        .size(px(32.0))
                        .rounded_full()
                        .bg(c.warning.alpha(0.15))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            mixtape_ui::components::Icon::new(IconName::Warning)
                                .size(px(16.0))
                                .color(c.warning.hsla()),
                        )
                        .into_any_element(),
                };
                div()
                    .flex()
                    .gap(px(12.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c.surface.alpha(0.6))
                    .child(avatar)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(s.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(11.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(super::widgets::ago(s.at_ms)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(s.body.clone()),
                            ),
                    )
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(t!("notif-eyebrow").to_uppercase()),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("notif-title")),
                    )
                    .child(div().max_w(px(620.0)).child(note(t!("notif-intro"), cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0))
                    .child(prefs)
                    .child(preview),
            )
            .into_any_element()
    }

    /// Bouton de la barre de lecture : session en cours, ou amis en ligne.
    pub(super) fn listen_participants(&self) -> Option<Vec<Peer>> {
        let view = self.social.listen.as_ref()?;
        Some(
            view.participants
                .iter()
                .filter(|p| !p.is_me)
                .map(|p| peer_for(&person(p.pseudo.as_deref(), &p.user), &p.user, Some(true)))
                .collect(),
        )
    }
}
