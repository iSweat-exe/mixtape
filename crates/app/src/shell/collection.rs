//! User playlists, as the screens display them.
//!
//! All of them come from the sharing node. A "local" playlist has the user as its only member
//! (saved to disk, shareable at any time), an "imported" playlist keeps the origin of its import,
//! and the others are shared. This snapshot is rebuilt whenever the node reports a change.

use std::collections::HashSet;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_p2p::{Activity, ActivityKind, LinkKind, PlaylistId, PublicKey, Role};
use mixtape_theme::Color;
use mixtape_ui::gpui;
use mixtape_ui::i18n::t;

use super::AppShell;
use super::widgets::person;

/// Origin of a playlist, used by the library filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistKind {
    Shared,
    Local,
    Imported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibMember {
    pub user: PublicKey,
    pub name: String,
    pub role: Role,
    pub me: bool,
    /// Best link to one of the member's devices (`None` for yourself).
    pub link: Option<LinkKind>,
    pub devices: usize,
}

impl LibMember {
    pub fn online(&self) -> bool {
        matches!(self.link, Some(LinkKind::Direct | LinkKind::Relay))
    }
}

/// Number of tracks examined to find a playlist's default cover.
const LEAD_TRACKS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct LibPlaylist {
    pub id: PlaylistId,
    pub title: String,
    /// Sidebar subtitle ("3 online", "Local").
    pub status: String,
    /// Home card subtitle ("38 tracks · with Ines, Malo").
    pub card_meta: String,
    pub monogram: String,
    pub color: Color,
    /// Cover image (local copy), if the playlist has one.
    pub cover: Option<std::path::PathBuf>,
    /// First tracks of the list: their cover is used as the default image.
    pub lead: Vec<mixtape_core::TrackRef>,
    pub kind: PlaylistKind,
    pub track_count: u32,
    pub minutes: u32,
    /// Members, owner first.
    pub members: Vec<LibMember>,
    pub online: u32,
    pub description: String,
    pub my_role: Option<Role>,
}

impl LibPlaylist {
    pub fn owner(&self) -> bool {
        self.my_role == Some(Role::Owner)
    }

    pub fn can_edit(&self) -> bool {
        self.my_role.is_some_and(Role::can_edit)
    }
}

/// Special state of a row in the track table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Normal,
    /// Spotify track without Premium: uncertain equivalent found elsewhere (score in %).
    NeedsPremium {
        score: u8,
    },
    /// Added offline, not yet sent to peers.
    PendingOffline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistRow {
    pub track: TrackRef,
    pub title: String,
    pub artist: String,
    pub provider: ProviderId,
    pub duration_ms: u64,
    /// Name of the person who added it, `None` if it was you.
    pub added_by: Option<String>,
    /// Key of the person who added it (yourself if unknown), for their photo.
    pub added_by_key: Option<PublicKey>,
    pub state: RowState,
}

/// History entry of a playlist (latest activities).
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEvent {
    pub when: String,
    pub who: String,
    pub who_key: PublicKey,
    pub me: bool,
    pub action: String,
    pub activity: String,
}

fn link_rank(l: LinkKind) -> u8 {
    match l {
        LinkKind::Direct => 0,
        LinkKind::Relay => 1,
        LinkKind::Connecting => 2,
        LinkKind::Offline => 3,
    }
}

/// Short sentence describing an activity, without the author's name.
pub(super) fn activity_action(
    a: &Activity,
    mine: bool,
) -> String {
    let you = mine.to_string();
    let title = |t: &TrackRef| t.title.clone().unwrap_or_else(|| t.id.clone());
    match &a.kind {
        ActivityKind::Created => t!("activity-created", you = you),
        ActivityKind::Joined => t!("activity-joined", you = you),
        ActivityKind::RoleChanged { user, pseudo, role } => match role {
            Some(r) => t!(
                "activity-role",
                name = person(pseudo.as_deref(), user),
                role = super::widgets::role_name(*r)
            ),
            None => t!("activity-revoked", name = person(pseudo.as_deref(), user)),
        },
        ActivityKind::Added(tracks) if tracks.len() == 1 => {
            format!("{} “{}”", t!("activity-added-one", you = you), title(&tracks[0]))
        }
        ActivityKind::Added(tracks) => t!("activity-added", count = tracks.len(), you = you),
        ActivityKind::Removed(tracks) => format!(
            "{} {}",
            t!("activity-removed", you = you),
            tracks.iter().map(title).collect::<Vec<_>>().join(", ")
        ),
        ActivityKind::Moved { track, to, .. } => format!(
            "{} “{}” {}",
            t!("activity-moved", you = you),
            title(track),
            if *to == 0 {
                t!("activity-moved-first")
            } else {
                t!("activity-moved-to", position = to + 1)
            }
        ),
        ActivityKind::Renamed { new, .. } => {
            format!("{} “{new}”", t!("activity-renamed", you = you))
        }
        ActivityKind::DescriptionChanged => t!("activity-description", you = you),
        ActivityKind::OwnerChanged { to, pseudo } => {
            t!("activity-owner", name = person(pseudo.as_deref(), to))
        }
        ActivityKind::LinksRevoked => t!("activity-links-revoked"),
        ActivityKind::ListenedTogether { title, .. } => {
            format!("{} “{title}” {}", t!("activity-listened"), t!("activity-with-you"))
        }
    }
}

impl AppShell {
    pub(super) fn rebuild_collections(&mut self) {
        let me = self.sharing.me_key();
        let diag = self.sharing.diag_ref().cloned();
        let views = self.sharing.playlists().to_vec();
        let mut out = Vec::with_capacity(views.len());
        for v in &views {
            let link_of = |user: &PublicKey| {
                diag.as_ref().and_then(|d| {
                    d.peers
                        .iter()
                        .filter(|p| p.playlist == v.id && &p.user == user)
                        .map(|p| p.link)
                        .min_by_key(|l| link_rank(*l))
                })
            };
            let mut members: Vec<LibMember> = v
                .members
                .iter()
                .map(|m| {
                    let mine = Some(m.user) == me;
                    LibMember {
                        user: m.user,
                        name: if mine { t!("you") } else { person(m.pseudo.as_deref(), &m.user) },
                        role: m.role,
                        me: mine,
                        link: if mine { None } else { link_of(&m.user) },
                        devices: v.devices.iter().filter(|(_, u)| *u == m.user).count(),
                    }
                })
                .collect();
            members.sort_by_key(|m| (m.role != Role::Owner, !m.me));
            let online = members.iter().filter(|m| m.online()).count() as u32;
            let kind = if members.len() > 1 {
                PlaylistKind::Shared
            } else if v.origin.is_some() {
                PlaylistKind::Imported
            } else {
                PlaylistKind::Local
            };
            let total_ms: u64 =
                v.tracks.iter().map(|t| u64::from(t.track.duration_ms.unwrap_or(0))).sum();
            let (monogram, color) = super::widgets::playlist_cover(v);
            let color = v.settings.color.map(super::polish::color_u32).unwrap_or(color);
            let cover = v.settings.cover.as_deref().and_then(super::manage::cover_path);
            let status = match kind {
                PlaylistKind::Shared if online > 0 => t!("lib-online", count = online),
                PlaylistKind::Shared => t!("lib-offline"),
                PlaylistKind::Local => t!("lib-local"),
                PlaylistKind::Imported => t!("lib-imported"),
            };
            let others: Vec<&str> =
                members.iter().filter(|m| !m.me).map(|m| m.name.as_str()).take(3).collect();
            let card_meta = match kind {
                PlaylistKind::Shared => {
                    t!("lib-card-shared", tracks = v.tracks.len(), names = others.join(", "))
                }
                _ => t!("atp-meta-local", tracks = v.tracks.len()),
            };
            out.push(LibPlaylist {
                id: v.id,
                title: v.title.clone(),
                status,
                card_meta,
                monogram,
                color,
                cover,
                lead: v.tracks.iter().take(LEAD_TRACKS).map(|t| t.track.clone()).collect(),
                kind,
                track_count: v.tracks.len() as u32,
                minutes: (total_ms / 60_000) as u32,
                members,
                online,
                description: v.description.clone(),
                my_role: v.my_role,
            });
        }
        self.lib.playlists = out;
        self.rebuild_rows();
    }

    pub(super) fn rebuild_rows(&mut self) {
        let super::Screen::Shared(id) = self.screen else {
            return;
        };
        let Some(view) = self.sharing.playlists().iter().find(|p| p.id == id).cloned() else {
            self.lib.playlist_rows.clear();
            self.listens.history.clear();
            return;
        };
        let me = self.sharing.me_key();
        let premium = self.services.spotify.can_stream();
        let unsent_since = self.sharing.service_handle().and_then(|s| s.node().unsent_since(&id));
        // Uncertain match pending: the row offers "Use".
        let pending =
            self.services.pending_match.as_ref().map(|m| {
                (m.original.to_string(), m.options.first().map(|(_, s)| (s * 100.0) as u8))
            });
        self.lib.playlist_rows = view
            .tracks
            .iter()
            .map(|e| {
                let t = &e.track;
                let mine = e.added_by.is_some() && e.added_by == me;
                let state = match &pending {
                    Some((key, Some(score)))
                        if *key == t.to_string()
                            && t.provider == ProviderId::Spotify
                            && !premium =>
                    {
                        RowState::NeedsPremium { score: *score }
                    }
                    _ if mine && unsent_since.is_some_and(|s| e.added_at_ms >= s) => {
                        RowState::PendingOffline
                    }
                    _ => RowState::Normal,
                };
                PlaylistRow {
                    track: t.clone(),
                    title: t.title.clone().unwrap_or_else(|| t.id.clone()),
                    artist: t.artist.clone().unwrap_or_default(),
                    provider: t.provider,
                    duration_ms: u64::from(t.duration_ms.unwrap_or(0)),
                    added_by: (!mine).then(|| {
                        e.added_by
                            .map(|k| person(e.added_by_pseudo.as_deref(), &k))
                            .unwrap_or_default()
                    }),
                    added_by_key: e.added_by.or(me),
                    state,
                }
            })
            .collect();
        let hidden: HashSet<String> = self.listens.history_hidden.clone();
        let cleared = self.listens.history_cleared.get(&id).copied().unwrap_or(0);
        let activity = self
            .sharing
            .service_handle()
            .map(|s| s.node().activity(&id))
            .unwrap_or_default();
        self.listens.history = activity
            .into_iter()
            .filter(|a| a.at_ms > cleared && !hidden.contains(&a.id))
            .take(6)
            .map(|a| {
                let mine = Some(a.author) == me;
                HistoryEvent {
                    when: super::widgets::short_when(a.at_ms),
                    who: if mine {
                        t!("you-capital")
                    } else {
                        person(a.author_pseudo.as_deref(), &a.author)
                    },
                    who_key: a.author,
                    me: mine,
                    action: activity_action(&a, mine),
                    activity: a.id.clone(),
                }
            })
            .collect();
    }

    pub(super) fn open_playlist_index(&self) -> Option<usize> {
        match self.screen {
            super::Screen::Shared(id) => self.lib.playlists.iter().position(|p| p.id == id),
            _ => None,
        }
    }
}

impl AppShell {
    /// Tracks targeted by a menu (row, selection, queue).
    pub(super) fn target_tracks(
        &self,
        target: super::overlay::MenuTarget,
    ) -> Vec<TrackRef> {
        use super::overlay::MenuTarget;
        match target {
            MenuTarget::PlaylistRow(row) => self
                .lib
                .playlist_rows
                .get(row)
                .map(|r| vec![r.track.clone()])
                .unwrap_or_default(),
            MenuTarget::Selection => self
                .lib
                .selected_rows
                .iter()
                .filter_map(|r| self.lib.playlist_rows.get(*r))
                .map(|r| r.track.clone())
                .collect(),
            MenuTarget::QueueRow(i) => {
                self.queue.tracks().get(i).and_then(|t| self.enrich(t)).into_iter().collect()
            }
            MenuTarget::Remote => self
                .layer
                .menu_remote
                .as_ref()
                .and_then(|id| self.services.catalog.get(id))
                .map(|t| vec![t.track_ref()])
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Adds tracks to playlist `index` (local files are ignored).
    pub(super) fn add_tracks_to(
        &mut self,
        index: usize,
        tracks: &[TrackRef],
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(id) = self.lib.playlists.get(index).map(|p| p.id) else {
            return;
        };
        let items: Vec<(TrackRef, Option<String>)> =
            tracks.iter().filter_map(|t| self.enrich(t)).map(|t| (t, None)).collect();
        if items.is_empty() {
            return;
        }
        self.shared_edit(cx, move |n| n.push_tracks(&id, &items));
    }

    /// Removes rows from the open playlist, last to first.
    pub(super) fn remove_rows(
        &mut self,
        mut rows: Vec<usize>,
        cx: &mut gpui::Context<Self>,
    ) {
        let super::Screen::Shared(id) = self.screen else {
            return;
        };
        rows.sort_unstable_by(|a, b| b.cmp(a));
        rows.dedup();
        self.shared_edit(cx, move |n| {
            for r in rows {
                n.remove_track(&id, r)?;
            }
            Ok(())
        });
        self.rebuild_rows();
    }

    pub(super) fn move_row(
        &mut self,
        from: usize,
        to: usize,
        cx: &mut gpui::Context<Self>,
    ) {
        let super::Screen::Shared(id) = self.screen else {
            return;
        };
        self.shared_edit(cx, move |n| n.move_track(&id, from, to));
        self.rebuild_rows();
    }

    /// Deletes a playlist (owner: also removes all members) or leaves it.
    pub(super) fn delete_playlist(
        &mut self,
        index: usize,
        for_all: bool,
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(p) = self.lib.playlists.get(index).cloned() else {
            return;
        };
        let id = p.id;
        let others: Vec<PublicKey> = p.members.iter().filter(|m| !m.me).map(|m| m.user).collect();
        let owner = p.owner();
        self.shared_edit(cx, move |n| {
            if owner && for_all {
                for u in others {
                    n.set_role(&id, u, None)?;
                }
            }
            n.leave(&id)
        });
        self.lib.pinned.clear();
    }

    /// Copies an invite link (editor role, valid 7 days) for playlist `index`.
    pub(super) fn copy_invite(
        &mut self,
        index: usize,
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(id) = self.lib.playlists.get(index).map(|p| p.id) else {
            return;
        };
        let Some(service) = self.sharing.service_handle() else {
            return;
        };
        if let Ok(link) = service.node().invite(
            &id,
            Role::Editor,
            std::time::Duration::from_secs(7 * 24 * 3600),
            false,
        ) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
        }
    }

    pub(super) fn member_key(
        &self,
        index: usize,
    ) -> Option<PublicKey> {
        self.open_playlist_index()
            .and_then(|i| self.lib.playlists.get(i))
            .and_then(|p| p.members.get(index))
            .map(|m| m.user)
    }

    /// "Use": accepts the proposed equivalent for the current track.
    pub(super) fn accept_pending_match(
        &mut self,
        cx: &mut gpui::Context<Self>,
    ) {
        self.answer_match(true, cx);
        self.rebuild_rows();
    }
}

impl AppShell {
    /// Name shown to friends (Settings › Network), otherwise "You".
    pub(super) fn my_name(&self) -> String {
        // The display name chosen for sharing, otherwise the name of the profile.
        self.settings
            .network
            .pseudo()
            .or_else(|| self.profile.active.name.clone())
            .unwrap_or_else(|| self.profile_name())
    }

    /// The user's avatar, coloured from their key.
    pub(super) fn me_peer(&self) -> mixtape_ui::components::Peer {
        let name = self.my_name();
        let online = self.sharing.service_handle().is_some_and(|s| s.node().is_online());
        let color = super::polish::color_u32(
            super::polish::AVATAR_COLORS
                [self.settings.app.color % super::polish::AVATAR_COLORS.len()],
        );
        mixtape_ui::components::Peer::new(name, color)
            .online(online)
            .image(crate::avatars::mine())
    }

    /// "Good morning", "Good afternoon" or "Good evening", by local time.
    pub(super) fn greeting(&self) -> String {
        use chrono::Timelike;
        let name = self.my_name();
        match chrono::Local::now().hour() {
            5..=11 => t!("greeting-morning", name = name),
            12..=17 => t!("greeting-afternoon", name = name),
            _ => t!("greeting-evening", name = name),
        }
    }

    /// Plays a single track (seen at a friend's, or in a notification…).
    pub(super) fn play_track_ref(
        &mut self,
        track: &TrackRef,
        cx: &mut gpui::Context<Self>,
    ) {
        self.ensure_catalog(track);
        self.play_collection(std::slice::from_ref(&track.id), 0, None, cx);
    }
}
