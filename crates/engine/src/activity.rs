//! What happened in a playlist (who added, removed or renamed what), and undoing it.

use mixtape_share::{Activity, ActivityKind, PublicKey};
use serde::Serialize;

use crate::{Playlists, TrackDto};

/// Most entries shown.
const SHOWN: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDto {
    pub id: String,
    /// Who did it.
    pub name: String,
    pub mine: bool,
    /// Milliseconds since the Unix epoch.
    pub at: u64,
    /// `created`, `joined`, `role`, `revoked`, `added`, `removed`, `moved`, `renamed`,
    /// `description`, `owner`, `linksRevoked` or `listened`.
    pub kind: &'static str,
    /// The tracks added, removed or moved.
    pub tracks: Vec<TrackDto>,
    /// The member concerned.
    pub target: Option<String>,
    /// The role given (`editor`, `reader` or `owner`).
    pub role: &'static str,
    /// The former name of the playlist.
    pub old: Option<String>,
    /// The listening session's title.
    pub title: Option<String>,
    /// Where a moved track went, from 1.
    pub position: Option<usize>,
    pub minutes: Option<u32>,
    pub undoable: bool,
}

fn name_of(
    pseudo: Option<String>,
    user: &PublicKey,
) -> String {
    pseudo.unwrap_or_else(|| user.to_string().chars().take(8).collect())
}

/// What one change was, in the terms of the interface.
fn describe(
    kind: ActivityKind,
    dto: &mut ActivityDto,
) {
    dto.kind = match kind {
        ActivityKind::Created => "created",
        ActivityKind::Joined => "joined",
        ActivityKind::RoleChanged { user, pseudo, role } => {
            dto.target = Some(name_of(pseudo, &user));
            match role {
                Some(role) => {
                    dto.role = crate::playlists::role_name(role);
                    "role"
                }
                None => "revoked",
            }
        }
        ActivityKind::Added(tracks) => {
            dto.tracks = tracks.iter().map(TrackDto::from).collect();
            "added"
        }
        ActivityKind::Removed(tracks) => {
            dto.tracks = tracks.iter().map(TrackDto::from).collect();
            "removed"
        }
        ActivityKind::Moved { track, to, .. } => {
            dto.tracks = vec![TrackDto::from(&track)];
            dto.position = Some(to + 1);
            "moved"
        }
        ActivityKind::Renamed { old, .. } => {
            dto.old = Some(old);
            "renamed"
        }
        ActivityKind::DescriptionChanged => "description",
        ActivityKind::OwnerChanged { to, pseudo } => {
            dto.target = Some(name_of(pseudo, &to));
            "owner"
        }
        ActivityKind::LinksRevoked => "linksRevoked",
        ActivityKind::ListenedTogether { title, minutes } => {
            dto.title = Some(title);
            dto.minutes = Some(minutes);
            "listened"
        }
    };
}

fn dto(
    activity: Activity,
    me: PublicKey,
    may_undo: bool,
) -> ActivityDto {
    let mut dto = ActivityDto {
        id: activity.id,
        mine: activity.author == me,
        name: name_of(activity.author_pseudo, &activity.author),
        at: activity.at_ms,
        undoable: may_undo && activity.undo.is_some(),
        ..ActivityDto::default()
    };
    describe(activity.kind, &mut dto);
    dto
}

impl Playlists {
    /// The latest changes of a playlist, most recent first.
    pub fn changes(
        &self,
        id: &str,
    ) -> Result<Vec<ActivityDto>, String> {
        let id = crate::playlists::parse_id(id)?;
        let node = self.service().node();
        let view = node.playlist(&id).ok_or("unknown playlist")?;
        let may_undo = view.my_role.is_some_and(mixtape_share::Role::can_edit);
        let me = node.identity().user();
        let mut found = node.activity(&id);
        found.sort_by_key(|a| std::cmp::Reverse(a.at_ms));
        found.truncate(SHOWN);
        Ok(found.into_iter().map(|a| dto(a, me, may_undo)).collect())
    }

    /// Undoes one change, as a new one signed by this person.
    pub fn undo(
        &self,
        id: &str,
        activity: &str,
    ) -> Result<(), String> {
        let id = crate::playlists::parse_id(id)?;
        self.service().node().undo(&id, activity).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::{ProviderId, TrackRef};

    use super::*;

    #[test]
    fn a_change_is_described_for_the_interface() {
        let mut moved = ActivityDto::default();
        let track = TrackRef::new(ProviderId::YtMusic, "a");
        describe(ActivityKind::Moved { track, from: 3, to: 0 }, &mut moved);
        assert_eq!((moved.kind, moved.position, moved.tracks.len()), ("moved", Some(1), 1));
        let mut listened = ActivityDto::default();
        describe(
            ActivityKind::ListenedTogether { title: "Night".into(), minutes: 12 },
            &mut listened,
        );
        assert_eq!(listened.title.as_deref(), Some("Night"));
        assert_eq!(listened.minutes, Some(12));
    }
}
