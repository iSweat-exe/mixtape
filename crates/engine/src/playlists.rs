//! The user's playlists: all of them are held by the sharing node, as in the desktop
//! application (same identity, same copy on disk).

use std::time::Duration;

use mixtape_p2p::Service;
use mixtape_share::PublicKey;
use mixtape_share::{ActivityKind, PlaylistId, PlaylistView, Role};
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDto {
    pub id: String,
    pub title: String,
    pub description: String,
    /// `owner`, `editor`, `reader` or empty.
    pub my_role: &'static str,
    pub tracks: Vec<TrackDto>,
    pub members: Vec<MemberDto>,
}

/// A track someone else added to one of the shared playlists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdditionDto {
    pub track: TrackDto,
    pub by: String,
    pub playlist_id: String,
    pub playlist: String,
    /// Milliseconds since the Unix epoch.
    pub at: u64,
}

fn role_name(role: Role) -> &'static str {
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
        title: p.title.clone(),
        track_count: p.tracks.len(),
        members: p.members.len(),
        image: p.tracks.iter().find_map(|t| t.track.artwork_url.clone()),
    }
}

fn parse_id(id: &str) -> Result<PlaylistId, String> {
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

    /// Starts the node. Blocking.
    pub fn start(settings: &NetworkSettings) -> Result<Self, String> {
        let service = Service::start(settings.config(), settings.pseudo()).map_err(err)?;
        if settings.offline {
            service.block_on(service.node().set_online(false));
        }
        Ok(Self(service))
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
            tracks: view.tracks.iter().map(|t| TrackDto::from(&t.track)).collect(),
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

    /// A link to join, valid seven days, for one person.
    pub fn invite(
        &self,
        id: &str,
        role: &str,
    ) -> Result<String, String> {
        let role = parse_role(role).ok_or("unknown role")?;
        self.0.node().invite(&parse_id(id)?, role, INVITE_TTL, true).map_err(err)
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

    /// Takes a change of playlists or peers since the last call.
    pub fn changed(&self) -> bool {
        // Events carrying data are not used yet: emptied so they do not pile up.
        let _ = self.0.take_events();
        self.0.take_dirty()
    }

    pub fn set_online(
        &self,
        online: bool,
    ) {
        self.0.block_on(self.0.node().set_online(online));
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
    fn roles_and_identifiers_are_checked() {
        assert_eq!(parse_role("editor"), Some(Role::Editor));
        assert_eq!(parse_role("owner"), None);
        assert!(parse_id("not an id").is_err());
    }
}
