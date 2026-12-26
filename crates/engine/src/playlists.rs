//! The user's playlists: all of them are held by the sharing node, as in the desktop
//! application (same identity, same copy on disk).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use data_encoding::BASE64;
use mixtape_p2p::{OwnDeviceStatus, Service};
use mixtape_share::PublicKey;
use mixtape_share::personal::Personal;
use mixtape_share::{
    ActivityKind, LinkKind, PlaylistId, PlaylistSettings, PlaylistView, Role, Visibility,
};
use mixtape_userdata::avatars;
use mixtape_userdata::settings::NetworkSettings;
use serde::Serialize;

use crate::TrackDto;
use crate::notices::{Connection, Entry, Feed, What};

const INVITE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberDto {
    pub user: String,
    pub name: String,
    pub role: &'static str,
    pub me: bool,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummaryDto {
    pub id: String,
    pub title: String,
    pub track_count: usize,
    pub members: usize,
    pub image: Option<String>,
    /// Tracks may be added to it.
    pub can_edit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDto {
    pub id: String,
    pub title: String,
    pub description: String,
    /// `owner`, `editor`, `reader` or empty.
    pub my_role: &'static str,
    /// The picture chosen for it, as a data URL.
    pub cover: Option<String>,
    /// `private`, `friends` or `link`.
    pub visibility: &'static str,
    pub tracks: Vec<TrackDto>,
    /// Who added each track, in the order of `tracks`; `None` when it is not known.
    pub added_by: Vec<Option<AuthorDto>>,
    pub members: Vec<MemberDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuthorDto {
    pub user: String,
    pub name: String,
    pub me: bool,
}

/// How far a friend who is connected is: the round trip to their nearest device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerDto {
    pub user: String,
    pub rtt_ms: Option<u32>,
    /// The link goes through a relay server.
    pub relay: bool,
}

/// One line per person who is connected: a direct link wins over a relayed one, then the
/// shortest round trip.
fn nearest(links: impl Iterator<Item = (String, LinkKind, Option<u32>)>) -> Vec<PeerDto> {
    let mut found: BTreeMap<String, PeerDto> = BTreeMap::new();
    for (user, link, rtt_ms) in links {
        if !matches!(link, LinkKind::Direct | LinkKind::Relay) {
            continue;
        }
        let peer = PeerDto { user: user.clone(), rtt_ms, relay: link == LinkKind::Relay };
        let rank = |p: &PeerDto| (p.relay, p.rtt_ms.unwrap_or(u32::MAX));
        match found.get_mut(&user) {
            Some(best) if rank(best) <= rank(&peer) => {}
            Some(best) => *best = peer,
            None => {
                found.insert(user, peer);
            }
        }
    }
    found.into_values().collect()
}

/// Another device of the same person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnDeviceDto {
    pub id: String,
    /// `windows`, `macos`, `linux`, `android`, `ios`; empty before the first exchange.
    pub system: String,
    /// Last exchange, in milliseconds since the Unix epoch.
    pub synced_at: Option<u64>,
}

/// A track someone else added to one of the shared playlists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdditionDto {
    pub track: TrackDto,
    pub by: String,
    /// The key of that person.
    pub user: String,
    pub playlist_id: String,
    pub playlist: String,
    /// Milliseconds since the Unix epoch.
    pub at: u64,
}

/// A playlist a friend offers to share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferDto {
    pub id: String,
    pub title: String,
    pub from: String,
    pub track_count: u32,
}

/// The pictures of a playlist are JPEG: see [`Playlists::set_cover`].
fn data_url(cover: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", BASE64.encode(cover))
}

fn visibility_name(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::Private => "private",
        Visibility::Friends => "friends",
        Visibility::Link => "link",
    }
}

fn parse_visibility(name: &str) -> Option<Visibility> {
    match name {
        "private" => Some(Visibility::Private),
        "friends" => Some(Visibility::Friends),
        "link" => Some(Visibility::Link),
        _ => None,
    }
}

pub(crate) fn role_name(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Editor => "editor",
        Role::Reader => "reader",
    }
}

fn parse_role(name: &str) -> Option<Role> {
    match name {
        "editor" => Some(Role::Editor),
        "reader" => Some(Role::Reader),
        _ => None,
    }
}

fn summary(p: &PlaylistView) -> PlaylistSummaryDto {
    PlaylistSummaryDto {
        id: p.id.to_string(),
        can_edit: p.my_role.is_some_and(Role::can_edit),
        title: p.title.clone(),
        track_count: p.tracks.len(),
        members: p.members.len(),
        image: p
            .settings
            .cover
            .as_deref()
            .map(data_url)
            .or_else(|| p.tracks.iter().find_map(|t| t.track.artwork_url.clone())),
    }
}

pub(crate) fn parse_id(id: &str) -> Result<PlaylistId, String> {
    id.parse().map_err(|_| "unknown playlist".to_owned())
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Debug)]
pub struct Playlists(Service);

impl Playlists {
    /// The profile photo sent to friends.
    pub fn set_avatar(
        &self,
        avatar: Option<Vec<u8>>,
    ) {
        self.0.node().set_avatar(avatar);
    }

    /// The pictures of the people met here, by user. Those of friends who are away are the
    /// last ones they sent.
    pub fn photos(&self) -> Vec<(String, PathBuf)> {
        let node = self.0.node();
        avatars::set_my_key(&node.identity().user());
        for friend in node.friends() {
            // Neither: nothing was announced since the launch.
            if friend.avatar.is_some() || friend.app_version.is_some() {
                avatars::update_friend(&friend.user, friend.avatar.as_deref());
            }
        }
        avatars::known()
            .into_iter()
            .map(|(user, path)| (user.to_string(), path))
            .collect()
    }

    /// The name friends see from now on.
    pub fn set_name(
        &self,
        name: Option<String>,
    ) {
        self.0.node().set_pseudo(name);
    }

    /// Starts the node. Blocking.
    pub fn start(settings: &NetworkSettings) -> Result<Self, String> {
        let service = Service::start(settings.config(), settings.pseudo()).map_err(err)?;
        if settings.offline {
            service.block_on(service.node().set_online(false));
        }
        Ok(Self(service))
    }

    /// Keeps this data alike on the person's devices, from now on.
    pub fn follow_own_devices(
        &self,
        data: Arc<dyn Personal>,
    ) {
        self.0.node().follow_own_devices(data);
    }

    /// Exchanges with the person's other devices; returns how many were reached. `force` also
    /// tries those that did not answer lately. Blocking.
    pub fn sync_own_devices(
        &self,
        force: bool,
    ) -> usize {
        self.0.block_on(self.0.node().sync_own_devices(force))
    }

    pub fn own_devices(&self) -> Vec<OwnDeviceDto> {
        let dto = |d: OwnDeviceStatus| OwnDeviceDto {
            id: d.device.to_string(),
            system: d.system,
            synced_at: d.synced_at_ms,
        };
        self.0.node().own_devices().into_iter().map(dto).collect()
    }

    /// Where this device is reached, for the one being paired.
    pub fn address_card(&self) -> Option<String> {
        self.0.node().address_card().ok()
    }

    pub fn list(&self) -> Vec<PlaylistSummaryDto> {
        self.0.node().playlists().iter().map(summary).collect()
    }

    /// The latest tracks added by others, most recent first.
    pub fn recent_additions(
        &self,
        limit: usize,
    ) -> Vec<AdditionDto> {
        let node = self.0.node();
        let me = node.diagnostics().user;
        let mut found: Vec<AdditionDto> = node
            .playlists()
            .iter()
            .flat_map(|p| {
                p.tracks.iter().filter_map(move |entry| {
                    let author = entry.added_by.filter(|a| *a != me)?;
                    Some(AdditionDto {
                        track: TrackDto::from(&entry.track),
                        by: entry
                            .added_by_pseudo
                            .clone()
                            .unwrap_or_else(|| author.to_string().chars().take(8).collect()),
                        user: author.to_string(),
                        playlist_id: p.id.to_string(),
                        playlist: p.title.clone(),
                        at: entry.added_at_ms,
                    })
                })
            })
            .collect();
        found.sort_by_key(|a| std::cmp::Reverse(a.at));
        found.truncate(limit);
        found
    }

    pub fn get(
        &self,
        id: &str,
    ) -> Result<PlaylistDto, String> {
        let id = parse_id(id)?;
        let node = self.0.node();
        let view = node.playlist(&id).ok_or("unknown playlist")?;
        let diag = node.diagnostics();
        let me = diag.user;
        let online =
            |user: PublicKey| diag.peers.iter().any(|p| p.playlist == id && p.user == user);
        let mut members: Vec<MemberDto> = view
            .members
            .iter()
            .map(|m| {
                let user = m.user.to_string();
                MemberDto {
                    name: m.pseudo.clone().unwrap_or_else(|| user.chars().take(8).collect()),
                    role: role_name(m.role),
                    me: m.user == me,
                    online: m.user == me || online(m.user),
                    user,
                }
            })
            .collect();
        members.sort_by_key(|m| (m.role != "owner", !m.me));
        Ok(PlaylistDto {
            id: id.to_string(),
            title: view.title,
            description: view.description,
            my_role: view.my_role.map_or("", role_name),
            cover: view.settings.cover.as_deref().map(data_url),
            visibility: visibility_name(view.settings.visibility),
            tracks: view.tracks.iter().map(|t| TrackDto::from(&t.track)).collect(),
            added_by: view
                .tracks
                .iter()
                .map(|t| {
                    let author = t.added_by?;
                    let name = t
                        .added_by_pseudo
                        .clone()
                        .unwrap_or_else(|| author.to_string().chars().take(8).collect());
                    Some(AuthorDto { user: author.to_string(), name, me: author == me })
                })
                .collect(),
            members,
        })
    }

    pub fn create(
        &self,
        title: &str,
    ) -> Result<String, String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("a title is required".into());
        }
        self.0.node().create_playlist(title).map(|id| id.to_string()).map_err(err)
    }

    /// A playlist made by an import, its tracks added at once.
    pub fn create_imported(
        &self,
        title: &str,
        origin: &str,
        tracks: &[(mixtape_core::TrackRef, Option<String>)],
    ) -> Result<String, String> {
        self.0
            .node()
            .create_imported(title, origin, tracks)
            .map(|id| id.to_string())
            .map_err(err)
    }

    pub fn leave(
        &self,
        id: &str,
    ) -> Result<(), String> {
        self.0.node().leave(&parse_id(id)?).map_err(err)
    }

    pub fn rename(
        &self,
        id: &str,
        title: &str,
        description: &str,
    ) -> Result<(), String> {
        let id = parse_id(id)?;
        let node = self.0.node();
        let view = node.playlist(&id).ok_or("unknown playlist")?;
        if view.title != title && !title.trim().is_empty() {
            node.set_title(&id, title.trim()).map_err(err)?;
        }
        if view.description != description {
            node.set_description(&id, description).map_err(err)?;
        }
        Ok(())
    }

    /// Changes what only the owner of a playlist may change.
    fn change_settings(
        &self,
        id: &str,
        change: impl FnOnce(&mut PlaylistSettings),
    ) -> Result<(), String> {
        let id = parse_id(id)?;
        let node = self.0.node();
        let view = node.playlist(&id).ok_or("unknown playlist")?;
        if view.my_role != Some(Role::Owner) {
            return Err("only the owner can change this".into());
        }
        let mut settings = view.settings;
        change(&mut settings);
        node.set_settings(&id, &settings).map_err(err)
    }

    /// Gives the playlist a picture (any image file, as base64), or takes it away.
    pub fn set_cover(
        &self,
        id: &str,
        picture: Option<&str>,
    ) -> Result<(), String> {
        let cover = match picture {
            Some(text) => {
                let bytes = BASE64.decode(text.as_bytes()).map_err(err)?;
                Some(avatars::square_jpeg(&bytes)?)
            }
            None => None,
        };
        self.change_settings(id, |s| s.cover = cover)
    }

    /// Who may find the playlist: invited people, friends, or anyone with the link.
    pub fn set_visibility(
        &self,
        id: &str,
        visibility: &str,
    ) -> Result<(), String> {
        let visibility = parse_visibility(visibility).ok_or("unknown visibility")?;
        self.change_settings(id, |s| s.visibility = visibility)
    }

    /// Playlists friends offer, not yet answered.
    pub fn offers(&self) -> Vec<OfferDto> {
        self.0
            .node()
            .offers()
            .into_iter()
            .map(|invite| OfferDto {
                id: invite.playlist.to_string(),
                from: invite
                    .inviter
                    .clone()
                    .unwrap_or_else(|| invite.playlist.owner.to_string().chars().take(8).collect()),
                title: invite.title,
                track_count: invite.track_count,
            })
            .collect()
    }

    /// Joins an offered playlist. Blocking.
    pub fn accept_offer(
        &self,
        id: &str,
    ) -> Result<String, String> {
        let id = parse_id(id)?;
        let offer = self.0.node().offers().into_iter().find(|o| o.playlist == id);
        self.join(&offer.ok_or("this offer has expired")?.to_link())
    }

    pub fn decline_offer(
        &self,
        id: &str,
    ) -> Result<(), String> {
        self.0.node().decline_offer(&parse_id(id)?);
        Ok(())
    }

    pub fn add(
        &self,
        id: &str,
        track: &TrackDto,
    ) -> Result<(), String> {
        let track = track.to_ref().ok_or("unknown service")?;
        self.0.node().push_track(&parse_id(id)?, &track).map_err(err)
    }

    pub fn remove(
        &self,
        id: &str,
        index: usize,
    ) -> Result<(), String> {
        self.0.node().remove_track(&parse_id(id)?, index).map_err(err)
    }

    pub fn move_track(
        &self,
        id: &str,
        from: usize,
        to: usize,
    ) -> Result<(), String> {
        self.0.node().move_track(&parse_id(id)?, from, to).map_err(err)
    }

    /// A link to join, valid seven days, for one person. Blocking.
    pub fn invite(
        &self,
        id: &str,
        role: &str,
    ) -> Result<String, String> {
        let role = parse_role(role).ok_or("unknown role")?;
        let node = self.0.node();
        let link = node.invite(&parse_id(id)?, role, INVITE_TTL, true).map_err(err)?;
        Ok(self.0.block_on(node.shorten(mixtape_share::invite::SCHEME, link, INVITE_TTL)))
    }

    /// Joins from a link. Blocking.
    pub fn join(
        &self,
        link: &str,
    ) -> Result<String, String> {
        let node = self.0.node();
        self.0.block_on(node.join(link.trim())).map(|id| id.to_string()).map_err(err)
    }

    /// Changes a member's role, or removes them when `role` is empty.
    pub fn set_role(
        &self,
        id: &str,
        user: &str,
        role: &str,
    ) -> Result<(), String> {
        let id = parse_id(id)?;
        let node = self.0.node();
        let view = node.playlist(&id).ok_or("unknown playlist")?;
        let member = view
            .members
            .iter()
            .find(|m| m.user.to_string() == user)
            .ok_or("unknown member")?;
        let role = match role {
            "" => None,
            name => Some(parse_role(name).ok_or("unknown role")?),
        };
        node.set_role(&id, member.user, role).map_err(err)
    }

    /// What happened in each playlist, for the notifications.
    pub fn activity(&self) -> Vec<Feed> {
        let node = self.0.node();
        let me = node.identity().user();
        node.playlists()
            .iter()
            .map(|p| Feed {
                playlist_id: p.id.to_string(),
                title: p.title.clone(),
                entries: node
                    .activity(&p.id)
                    .into_iter()
                    .filter_map(|a| {
                        let what = match a.kind {
                            ActivityKind::Joined => What::Joined,
                            ActivityKind::Added(tracks) => {
                                What::Added(tracks.into_iter().filter_map(|t| t.title).collect())
                            }
                            _ => return None,
                        };
                        let author = a.author.to_string();
                        Some(Entry {
                            id: a.id,
                            name: a
                                .author_pseudo
                                .unwrap_or_else(|| author.chars().take(8).collect()),
                            mine: a.author == me,
                            at_ms: a.at_ms,
                            author,
                            what,
                        })
                    })
                    .collect(),
            })
            .collect()
    }

    pub fn connection(&self) -> Connection {
        let node = self.0.node();
        Connection {
            has_peers: node.playlists().iter().any(|p| p.devices.len() > 1),
            connected: node.connected_devices() > 0,
            online: node.is_online(),
            unsent: node.unsent_edits(),
        }
    }

    /// Takes a change of playlists or peers since the last call. Events carrying data are
    /// read by the [`Listener`](crate::Listener).
    pub fn changed(&self) -> bool {
        self.0.take_dirty()
    }

    pub(crate) fn service(&self) -> &Service {
        &self.0
    }

    pub fn set_online(
        &self,
        online: bool,
    ) {
        self.0.block_on(self.0.node().set_online(online));
    }

    /// The friends connected right now, and how far they are.
    pub fn peers(&self) -> Vec<PeerDto> {
        let diagnostics = self.0.node().diagnostics();
        nearest(diagnostics.peers.iter().map(|p| (p.user.to_string(), p.link, p.rtt_ms)))
    }

    /// Identity and network state, for the diagnostics of the settings.
    pub fn diagnostics(&self) -> Vec<(String, String)> {
        let d = self.0.node().diagnostics();
        let relays = d
            .home_relays
            .iter()
            .map(|(url, up)| format!("{url} ({})", if *up { "ok" } else { "-" }));
        vec![
            ("user".into(), d.user.to_string()),
            ("device".into(), d.device.to_string()),
            ("online".into(), d.online.to_string()),
            ("relay".into(), relays.collect::<Vec<_>>().join(", ")),
            ("peers".into(), d.peers.len().to_string()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_friend_is_as_far_as_their_best_link() {
        let link = |user: &str, kind, rtt| (user.to_owned(), kind, rtt);
        let peers = nearest(
            [
                link("lea", LinkKind::Relay, Some(20)),
                link("lea", LinkKind::Direct, Some(90)),
                link("lea", LinkKind::Direct, Some(40)),
                link("max", LinkKind::Offline, None),
                link("max", LinkKind::Connecting, None),
                link("zoe", LinkKind::Relay, Some(120)),
            ]
            .into_iter(),
        );
        assert_eq!(
            peers,
            [
                PeerDto { user: "lea".into(), rtt_ms: Some(40), relay: false },
                PeerDto { user: "zoe".into(), rtt_ms: Some(120), relay: true },
            ]
        );
    }

    #[test]
    fn roles_and_identifiers_are_checked() {
        assert_eq!(parse_role("editor"), Some(Role::Editor));
        assert_eq!(parse_role("owner"), None);
        assert!(parse_id("not an id").is_err());
    }
}
