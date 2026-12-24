//! Synchronized listening and social features (milestone 10).
//!
//! - **Synchronized listening**: the host publishes its playback state to the
//!   node; a guest loads the same track with its own account (or an equivalent
//!   version via the YouTube Music fallback), follows playback and pause, and
//!   catches up to the expected position when it drifts.
//! - **Playlist activity**, **Friends** and **Friend card**: read from the node.
//! - **System notifications**: invitation to listen, friend arrived, added
//!   tracks (grouped), lost connection; within the limits of the mockup.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::{Datelike, Local};
use mixtape_core::{ProviderId, TrackMeta, TrackRef};
use mixtape_p2p::{
    Activity, ActivityKind, Command, Compat, Event as SyncEvent, Friend, GuestRights, LinkKind,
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

use crate::dialogs::{Emit, Event};
use crate::shell::overlay::Modal;
use crate::shell::player_bar::provider_name;
use crate::shell::search::RemoteTrack;
use crate::shell::widgets::{
    card, clock, day_label, heading, note, peer_for, person, playlist_cover,
};
use crate::shell::{AppShell, Screen};

mod activity;
mod dialogs;
mod friends;
mod group_radio;
mod listen;
mod listen_page;
mod notifications;
mod session;
mod toasts;

/// Drift beyond which a guest re-aligns.
const DRIFT_SEEK_MS: i64 = 350;
/// Drift shown as "drifted".
const DRIFT_BAD_MS: i64 = 1000;
/// Minimum delay between two re-alignments (the stream needs to settle).
const SEEK_COOLDOWN_MS: u64 = 2500;
/// Added-track notifications are grouped over this window.
const ADDS_WINDOW_MS: u64 = 5 * 60_000;
/// At most one notification per minute per friend.
const PER_FRIEND_MS: u64 = 60_000;
/// Lost connection: warn after this delay with no peer.
const OFFLINE_AFTER_MS: u64 = 60_000;
const LISTEN_LINK_TTL: Duration = Duration::from_secs(6 * 3600);

use mixtape_core::now_ms;

/// A sent notification (kept for the settings preview).
#[derive(Debug, Clone)]
pub struct Sent {
    pub who: Option<(String, PublicKey)>,
    pub title: String,
    pub body: String,
    pub at_ms: u64,
}

/// Activity feed filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivityFilter {
    #[default]
    All,
    Adds,
    Removes,
    Listens,
    Members,
}

/// Tracks added by a friend, awaiting a grouped notification:
/// (window start, name, key, titles).
type PendingAdds = (u64, String, PublicKey, Vec<String>);

#[derive(Default)]
pub struct Social {
    pub listen: Option<ListenView>,
    pub friends: Vec<Friend>,
    activity: HashMap<PlaylistId, Vec<Activity>>,
    pub filter: ActivityFilter,
    /// Listen invitations shown at the bottom of the window.
    toasts: Vec<ListenInvite>,
    /// Host: last published state (track, playback, position, time).
    published: Option<(Option<PlaybackState>, Vec<String>)>,
    /// Guest: track requested from the engine to follow the host.
    following: Option<String>,
    /// When the guest last restarted the host's track.
    followed_at: u64,
    /// True while the guest applies the host's state: those plays and seeks
    /// are not requests to send back to the host.
    applying_host: bool,
    last_seek_ms: u64,
    seeks: Vec<u64>,
    resync: bool,
    pub recent: Vec<Sent>,
    /// Activities already seen, per playlist (replaced on each snapshot, so bounded by the history).
    seen: HashMap<PlaylistId, HashSet<String>>,
    /// Last notification per sender (friend, or title for anonymous ones).
    last_sent: HashMap<String, u64>,
    /// Arrivals already announced today: (friend, day).
    joined_today: HashSet<(String, i32, u32)>,
    pending_adds: HashMap<(PlaylistId, [u8; 32]), PendingAdds>,
    offline_since: Option<u64>,
    offline_notified: bool,
    ticks: u32,
    pub group_radio: group_radio::GroupRadio,
    pub message: Option<(bool, String)>,
    /// Friends whose notifications are no longer wanted.
    pub muted: HashSet<PublicKey>,
    /// Last outage: (start, return), for "What changed".
    pub last_offline: Option<(u64, u64)>,
    /// Conflicts settled, and already announced by the "Merged changes" dialog.
    pub resolved: HashSet<String>,
    pub announced: HashSet<String>,
    /// A playlist changed: look for a conflict on the next display.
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

fn tone_color(
    tone: Tone,
    cx: &App,
) -> Hsla {
    let c = &cx.theme().colors;
    match tone {
        Tone::Success => c.success.hsla(),
        Tone::Warning => c.warning.hsla(),
        Tone::Danger => c.danger.hsla(),
        Tone::Info => c.accent.hsla(),
        _ => c.text_secondary.hsla(),
    }
}

/// "Dot + text" badge (a participant's status, session state).
fn dot_label(
    text: String,
    tone: Tone,
    cx: &App,
) -> Div {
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

fn crumbs(
    parts: Vec<String>,
    cx: &App,
) -> Div {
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
                div().text_color(cx.theme().colors.text_primary.hsla()).child(p)
            } else {
                div().child(p)
            };
            sep.into_iter().chain(std::iter::once(text.into_any_element()))
        }))
}

fn mono(
    text: String,
    cx: &App,
) -> Div {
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
    fn node_service(&self) -> Option<std::sync::Arc<mixtape_p2p::Service>> {
        self.sharing.service_handle()
    }

    /// Track with its known metadata (title, artist, duration).
    pub(in crate::shell) fn enrich(
        &self,
        track: &TrackRef,
    ) -> Option<TrackRef> {
        if !track.provider.is_shareable() {
            return None;
        }
        let mut t = track.clone();
        if let Some(r) = self.services.catalog.get(&t.id).filter(|r| r.provider == t.provider) {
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

    /// Makes a track received from a peer known to the catalog (so it can be played).
    /// Cover of a received track (otherwise a stable monogram and colour).
    pub(in crate::shell) fn track_cover(
        &self,
        t: &TrackRef,
        size: f32,
        radius: f32,
    ) -> Cover {
        let title = track_title(t);
        let (monogram, color) = crate::library::placeholder(&title, &t.id);
        let url = t
            .artwork_url
            .clone()
            .or_else(|| self.services.catalog.get(&t.id).and_then(|r| r.artwork_url.clone()))
            .or_else(|| self.artwork.url_for(t.provider, &t.id, None));
        Cover::new(monogram, color)
            .size(px(size))
            .radius(px(radius))
            .image(url.and_then(|u| self.artwork.lookup(&u)))
    }

    /// Chosen cover of a shared playlist, if it has one.
    pub(in crate::shell) fn playlist_cover_image(
        &self,
        id: &PlaylistId,
    ) -> Option<std::path::PathBuf> {
        self.sharing
            .playlists()
            .iter()
            .find(|p| &p.id == id)
            .and_then(|p| p.settings.cover.as_deref())
            .and_then(crate::shell::manage::cover_path)
    }

    /// Track known only by its reference: minimal catalog entry.
    pub(in crate::shell) fn ensure_catalog(
        &mut self,
        t: &TrackRef,
    ) {
        if let Some(known) = self.services.catalog.get_mut(&t.id) {
            // Known entry without a cover: the peer's one completes it.
            if known.artwork_url.is_none() {
                known.artwork_url =
                    self.artwork.url_for(t.provider, &t.id, t.artwork_url.as_deref());
            }
            return;
        }
        let meta = TrackMeta {
            title: track_title(t),
            artists: t.artist.clone().into_iter().collect(),
            album: None,
            duration_ms: t.duration_ms,
            isrc: t.isrc.clone(),
            artwork_url: self.artwork.url_for(t.provider, &t.id, t.artwork_url.as_deref()),
        };
        self.services.catalog.insert(t.id.clone(), RemoteTrack::from_meta(t, &meta));
    }

    fn connected_providers(&self) -> Vec<String> {
        ProviderId::SERVICES
            .into_iter()
            .filter(|p| self.provider_usable(*p))
            .map(|p| p.as_str().to_owned())
            .collect()
    }

    /// Called by the sharing tick (200 ms): node events, listening follow-up,
    /// presence and notifications.
    pub(in crate::shell) fn social_tick(
        &mut self,
        dirty: bool,
        cx: &mut Context<Self>,
    ) {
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
                SyncEvent::ListenCommand { from, cmd, .. } => {
                    if let Command::Add(track) | Command::Play(track) = &cmd {
                        self.social.group_radio.remember(from, track.0.clone());
                    }
                    self.apply_listen_command(cmd, cx);
                }
                SyncEvent::ListenResync => self.social.resync = true,
                SyncEvent::ListenEnded => {
                    self.social.following = None;
                    self.social.published = None;
                    self.social.group_radio = Default::default();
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
            // Host role moved to this device: it takes over the shared queue.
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
        // Presence and notifications: once a second is enough.
        if self.social.ticks.is_multiple_of(5) {
            let listening = self.queue.current().and_then(|t| self.enrich(t));
            node.set_presence(listening.filter(|_| self.is_playing()), self.connected_providers());
            self.flush_adds();
            self.check_connection(node);
        }
        if dirty {
            cx.notify();
        }
    }
}
