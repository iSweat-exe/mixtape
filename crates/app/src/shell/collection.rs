//! Playlists de l'utilisateur, telles que les écrans les affichent.
//!
//! Toutes viennent du nœud de partage : une playlist « locale » est une
//! playlist dont on est le seul membre (enregistrée sur disque, partageable à
//! tout moment), une playlist « importée » porte l'origine de son import, et
//! les autres sont partagées. Cet instantané est recalculé quand le nœud
//! signale un changement.

use std::collections::HashSet;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_sync::{Activity, ActivityKind, LinkKind, PlaylistId, PublicKey, Role};
use mixtape_theme::Color;
use mixtape_ui::gpui;
use mixtape_ui::i18n::t;

use super::AppShell;
use super::widgets::person;

/// Origine d'une playlist, pour les filtres de la bibliothèque.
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
    /// Meilleur lien vers l'un de ses appareils (`None` pour soi).
    pub link: Option<LinkKind>,
    pub devices: usize,
}

impl LibMember {
    pub fn online(&self) -> bool {
        matches!(self.link, Some(LinkKind::Direct | LinkKind::Relay))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibPlaylist {
    pub id: PlaylistId,
    pub title: String,
    /// Sous-titre dans la barre latérale (« 3 en ligne », « Locale »).
    pub status: String,
    /// Sous-titre des cartes de l'accueil (« 38 pistes · avec Inès, Malo »).
    pub card_meta: String,
    pub monogram: String,
    pub color: Color,
    /// Image de pochette (copie locale), si la playlist en a une.
    pub cover: Option<std::path::PathBuf>,
    pub kind: PlaylistKind,
    pub track_count: u32,
    pub minutes: u32,
    /// Membres, propriétaire en premier.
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

/// État particulier d'une ligne du tableau des pistes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Normal,
    /// Titre Spotify sans Premium : équivalent incertain trouvé ailleurs (score en %).
    NeedsPremium {
        score: u8,
    },
    /// Ajoutée hors ligne, pas encore envoyée aux pairs.
    PendingOffline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistRow {
    pub track: TrackRef,
    pub title: String,
    pub artist: String,
    pub provider: ProviderId,
    pub duration_ms: u64,
    /// Nom de qui l'a ajoutée, `None` si c'est soi.
    pub added_by: Option<String>,
    pub state: RowState,
}

/// Entrée de l'historique d'une playlist (dernières activités).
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

/// Phrase courte d'une activité, sans le nom de l'auteur.
pub(super) fn activity_action(a: &Activity, mine: bool) -> String {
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
            format!(
                "{} « {} »",
                t!("activity-added-one", you = you),
                title(&tracks[0])
            )
        }
        ActivityKind::Added(tracks) => t!("activity-added", count = tracks.len(), you = you),
        ActivityKind::Removed(tracks) => format!(
            "{} {}",
            t!("activity-removed", you = you),
            tracks.iter().map(title).collect::<Vec<_>>().join(", ")
        ),
        ActivityKind::Moved { track, to, .. } => format!(
            "{} « {} » {}",
            t!("activity-moved", you = you),
            title(track),
            if *to == 0 {
                t!("activity-moved-first")
            } else {
                t!("activity-moved-to", position = to + 1)
            }
        ),
        ActivityKind::Renamed { new, .. } => {
            format!("{} « {new} »", t!("activity-renamed", you = you))
        }
        ActivityKind::DescriptionChanged => t!("activity-description", you = you),
        ActivityKind::OwnerChanged { to, pseudo } => {
            t!("activity-owner", name = person(pseudo.as_deref(), to))
        }
        ActivityKind::LinksRevoked => t!("activity-links-revoked"),
        ActivityKind::ListenedTogether { title, .. } => {
            format!(
                "{} « {title} » {}",
                t!("activity-listened"),
                t!("activity-with-you")
            )
        }
    }
}

impl AppShell {
    /// Recalcule les playlists affichées à partir du nœud.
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
                        name: if mine {
                            t!("you")
                        } else {
                            person(m.pseudo.as_deref(), &m.user)
                        },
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
            let total_ms: u64 = v
                .tracks
                .iter()
                .map(|t| u64::from(t.track.duration_ms.unwrap_or(0)))
                .sum();
            let (monogram, color) = super::widgets::playlist_cover(v);
            let color = v
                .settings
                .color
                .map(super::polish::color_u32)
                .unwrap_or(color);
            let cover = v
                .settings
                .cover
                .as_deref()
                .and_then(super::manage::cover_path);
            let status = match kind {
                PlaylistKind::Shared if online > 0 => t!("lib-online", count = online),
                PlaylistKind::Shared => t!("lib-offline"),
                PlaylistKind::Local => t!("lib-local"),
                PlaylistKind::Imported => t!("lib-imported"),
            };
            let others: Vec<&str> = members
                .iter()
                .filter(|m| !m.me)
                .map(|m| m.name.as_str())
                .take(3)
                .collect();
            let card_meta = match kind {
                PlaylistKind::Shared => t!(
                    "lib-card-shared",
                    tracks = v.tracks.len(),
                    names = others.join(", ")
                ),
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
                kind,
                track_count: v.tracks.len() as u32,
                minutes: (total_ms / 60_000) as u32,
                members,
                online,
                description: v.description.clone(),
                my_role: v.my_role,
            });
        }
        self.playlists = out;
        self.rebuild_rows();
    }

    /// Lignes et historique de la playlist ouverte.
    pub(super) fn rebuild_rows(&mut self) {
        let super::Screen::Shared(id) = self.screen else {
            return;
        };
        let Some(view) = self
            .sharing
            .playlists()
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            self.playlist_rows.clear();
            self.history.clear();
            return;
        };
        let me = self.sharing.me_key();
        let premium = self.spotify.can_stream();
        let unsent_since = self
            .sharing
            .service_handle()
            .and_then(|s| s.node().unsent_since(&id));
        // Correspondance incertaine en attente : la ligne propose « Utiliser ».
        let pending = self.pending_match.as_ref().map(|m| {
            (
                m.original.to_string(),
                m.options.first().map(|(_, s)| (s * 100.0) as u8),
            )
        });
        self.playlist_rows = view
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
                    state,
                }
            })
            .collect();
        let hidden: HashSet<String> = self.history_hidden.clone();
        let cleared = self.history_cleared.get(&id).copied().unwrap_or(0);
        let activity = self
            .sharing
            .service_handle()
            .map(|s| s.node().activity(&id))
            .unwrap_or_default();
        self.history = activity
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

    /// Index dans `playlists` de la playlist ouverte.
    pub(super) fn open_playlist_index(&self) -> Option<usize> {
        match self.screen {
            super::Screen::Shared(id) => self.playlists.iter().position(|p| p.id == id),
            _ => None,
        }
    }
}

impl AppShell {
    /// Pistes visées par un menu (ligne, sélection, file).
    pub(super) fn target_tracks(&self, target: super::overlay::MenuTarget) -> Vec<TrackRef> {
        use super::overlay::MenuTarget;
        match target {
            MenuTarget::PlaylistRow(row) => self
                .playlist_rows
                .get(row)
                .map(|r| vec![r.track.clone()])
                .unwrap_or_default(),
            MenuTarget::Selection => self
                .selected_rows
                .iter()
                .filter_map(|r| self.playlist_rows.get(*r))
                .map(|r| r.track.clone())
                .collect(),
            MenuTarget::QueueRow(i) => self
                .queue
                .tracks()
                .get(i)
                .and_then(|t| self.enrich(t))
                .into_iter()
                .collect(),
            MenuTarget::Remote => self
                .menu_remote
                .as_ref()
                .and_then(|id| self.catalog.get(id))
                .map(|t| vec![t.track_ref()])
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Ajoute des pistes à la playlist `index` (les fichiers locaux sont ignorés).
    pub(super) fn add_tracks_to(
        &mut self,
        index: usize,
        tracks: &[TrackRef],
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(id) = self.playlists.get(index).map(|p| p.id) else {
            return;
        };
        let items: Vec<(TrackRef, Option<String>)> = tracks
            .iter()
            .filter_map(|t| self.enrich(t))
            .map(|t| (t, None))
            .collect();
        if items.is_empty() {
            return;
        }
        self.shared_edit(cx, move |n| n.push_tracks(&id, &items));
    }

    /// Retire des lignes de la playlist ouverte (de la dernière à la première).
    pub(super) fn remove_rows(&mut self, mut rows: Vec<usize>, cx: &mut gpui::Context<Self>) {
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

    pub(super) fn move_row(&mut self, from: usize, to: usize, cx: &mut gpui::Context<Self>) {
        let super::Screen::Shared(id) = self.screen else {
            return;
        };
        self.shared_edit(cx, move |n| n.move_track(&id, from, to));
        self.rebuild_rows();
    }

    /// Supprime (propriétaire : retire aussi tous les membres) ou quitte une playlist.
    pub(super) fn delete_playlist(
        &mut self,
        index: usize,
        for_all: bool,
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(p) = self.playlists.get(index).cloned() else {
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
        self.pinned.clear();
    }

    /// Copie un lien d'invitation (éditeur, 7 jours) de la playlist `index`.
    pub(super) fn copy_invite(&mut self, index: usize, cx: &mut gpui::Context<Self>) {
        let Some(id) = self.playlists.get(index).map(|p| p.id) else {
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

    /// Clé du membre numéro `index` de la playlist ouverte.
    pub(super) fn member_key(&self, index: usize) -> Option<PublicKey> {
        self.open_playlist_index()
            .and_then(|i| self.playlists.get(i))
            .and_then(|p| p.members.get(index))
            .map(|m| m.user)
    }

    /// « Utiliser » : accepte l'équivalent proposé pour la piste en cours.
    pub(super) fn accept_pending_match(&mut self, cx: &mut gpui::Context<Self>) {
        self.answer_match(true, cx);
        self.rebuild_rows();
    }
}

impl AppShell {
    /// Le nom montré aux amis (Réglages › Réseau), sinon « Vous ».
    pub(super) fn my_name(&self) -> String {
        self.settings
            .network
            .pseudo()
            .unwrap_or_else(|| t!("you-capital"))
    }

    /// Avatar de l'utilisateur, couleur tirée de sa clé.
    pub(super) fn me_peer(&self) -> mixtape_ui::components::Peer {
        let name = self.my_name();
        let online = self
            .sharing
            .service_handle()
            .is_some_and(|s| s.node().is_online());
        let color = super::polish::color_u32(
            super::polish::AVATAR_COLORS
                [self.settings.app.color % super::polish::AVATAR_COLORS.len()],
        );
        mixtape_ui::components::Peer::new(name, color)
            .online(online)
            .image(crate::avatars::mine())
    }

    /// « Bonjour », « Bon après-midi » ou « Bonsoir », selon l'heure locale.
    pub(super) fn greeting(&self) -> String {
        use chrono::Timelike;
        let name = self.my_name();
        match chrono::Local::now().hour() {
            5..=11 => t!("greeting-morning", name = name),
            12..=17 => t!("greeting-afternoon", name = name),
            _ => t!("greeting-evening", name = name),
        }
    }

    /// Lit une piste seule (vue chez un ami, dans une notification…).
    pub(super) fn play_track_ref(&mut self, track: &TrackRef, cx: &mut gpui::Context<Self>) {
        self.ensure_catalog(track);
        self.play_collection(std::slice::from_ref(&track.id), 0, None, cx);
    }
}
