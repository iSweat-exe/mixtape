//! Activity feed of a playlist, rebuilt from signed messages.
//!
//! Loro does not keep "who did what" in a readable form. So the accepted updates
//! are replayed, in the order of their signed time, into a blank document, and
//! the state before and after each one is compared: tracks added, removed, moved,
//! title changed. Each step is attributed to the author of the update, whose
//! signature was verified.
//!
//! The member log adds creation, arrivals and role changes.

use iroh_base::PublicKey;
use loro::{ContainerTrait, LoroDoc, LoroValue, ValueOrContainer};
use mixtape_core::{ProviderId, TrackRef};

use crate::acl::{AclBody, Role};
use crate::playlist::{DESCRIPTION, SharedPlaylist, TITLE, TRACKS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityKind {
    Created,
    Joined,
    RoleChanged {
        user: PublicKey,
        pseudo: Option<String>,
        role: Option<Role>,
    },
    Added(Vec<TrackRef>),
    Removed(Vec<TrackRef>),
    Moved {
        track: TrackRef,
        from: usize,
        to: usize,
    },
    Renamed {
        old: String,
        new: String,
    },
    DescriptionChanged,
    /// Ownership transferred to a member.
    OwnerChanged {
        to: PublicKey,
        pseudo: Option<String>,
    },
    LinksRevoked,
    /// Synchronized listen done together (local log, see `social`).
    ListenedTogether {
        title: String,
        minutes: u32,
    },
}

/// How to undo a change: applied as a new edit, signed by whoever undoes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undo {
    /// Remove the added tracks (Loro element keys).
    Remove(Vec<String>),
    /// Put back removed tracks, at their old position.
    Restore(Vec<(usize, TrackRef)>),
    /// Move a moved track back to its old position.
    MoveBack { key: String, to: usize },
    /// Restore the old title.
    Rename(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    /// Stable id (for undoing from the UI).
    pub id: String,
    pub author: PublicKey,
    pub author_pseudo: Option<String>,
    pub at_ms: u64,
    pub kind: ActivityKind,
    pub undo: Option<Undo>,
}

#[derive(Default)]
struct Snapshot {
    title: String,
    description: String,
    tracks: Vec<(String, TrackRef)>,
}

fn snapshot(doc: &LoroDoc) -> Snapshot {
    let list = doc.get_movable_list(TRACKS);
    let tracks = (0..list.len())
        .filter_map(|i| match list.get(i)? {
            ValueOrContainer::Container(loro::Container::Map(m)) => {
                let track = track_ref_from_value(&m.get_deep_value())?;
                Some((m.id().to_string(), track))
            }
            _ => None,
        })
        .collect();
    Snapshot {
        title: doc.get_text(TITLE).to_string(),
        description: doc.get_text(DESCRIPTION).to_string(),
        tracks,
    }
}

/// Track described by a Loro map (without the author who added it).
pub fn track_ref_from_value(v: &LoroValue) -> Option<TrackRef> {
    let LoroValue::Map(map) = v else { return None };
    let s = |k: &str| match map.get(k) {
        Some(LoroValue::String(s)) => Some(s.to_string()),
        _ => None,
    };
    let provider: ProviderId = s("provider")?.parse().ok()?;
    let mut track = TrackRef::new(provider, s("id")?);
    track.isrc = s("isrc");
    track.title = s("title");
    track.artist = s("artist");
    track.artwork_url = s("artwork_url");
    track.duration_ms = match map.get("duration_ms") {
        Some(LoroValue::I64(n)) => Some(*n as u32),
        _ => None,
    };
    Some(track)
}

/// Differences between two states, in the order they are displayed.
fn diff(
    before: &Snapshot,
    after: &Snapshot,
) -> Vec<(ActivityKind, Option<Undo>)> {
    let mut out = Vec::new();
    if before.title != after.title && !before.title.is_empty() {
        out.push((
            ActivityKind::Renamed { old: before.title.clone(), new: after.title.clone() },
            Some(Undo::Rename(before.title.clone())),
        ));
    }
    if before.description != after.description {
        out.push((ActivityKind::DescriptionChanged, None));
    }
    let has = |list: &[(String, TrackRef)], k: &str| list.iter().any(|(key, _)| key == k);
    let added: Vec<&(String, TrackRef)> =
        after.tracks.iter().filter(|(k, _)| !has(&before.tracks, k)).collect();
    if !added.is_empty() {
        out.push((
            ActivityKind::Added(added.iter().map(|(_, t)| t.clone()).collect()),
            Some(Undo::Remove(added.iter().map(|(k, _)| k.clone()).collect())),
        ));
    }
    let removed: Vec<(usize, &TrackRef)> = before
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, (k, _))| !has(&after.tracks, k))
        .map(|(i, (_, t))| (i, t))
        .collect();
    if !removed.is_empty() {
        out.push((
            ActivityKind::Removed(removed.iter().map(|(_, t)| (*t).clone()).collect()),
            Some(Undo::Restore(removed.iter().map(|(i, t)| (*i, (*t).clone())).collect())),
        ));
    }
    // Move: among tracks present before and after, the one whose rank changed the most.
    let common_before: Vec<&String> =
        before.tracks.iter().map(|(k, _)| k).filter(|k| has(&after.tracks, k)).collect();
    let common_after: Vec<&String> =
        after.tracks.iter().map(|(k, _)| k).filter(|k| has(&before.tracks, k)).collect();
    if common_before != common_after {
        let moved = common_after
            .iter()
            .enumerate()
            .filter_map(|(ia, k)| {
                let ib = common_before.iter().position(|x| x == k)?;
                Some((ia.abs_diff(ib), *k))
            })
            // On a tie (two neighbours swapped), the first in the new order:
            // "moved up" reads more naturally than "moved down".
            .fold(None::<(usize, &String)>, |best, cur| match best {
                Some(b) if b.0 >= cur.0 => Some(b),
                _ => Some(cur),
            })
            .map(|(_, k)| k.clone());
        if let Some(key) = moved {
            let from = before.tracks.iter().position(|(k, _)| *k == key);
            let to = after.tracks.iter().position(|(k, _)| *k == key);
            if let (Some(from), Some(to)) = (from, to) {
                out.push((
                    ActivityKind::Moved { track: after.tracks[to].1.clone(), from, to },
                    Some(Undo::MoveBack { key, to: from }),
                ));
            }
        }
    }
    out
}

impl SharedPlaylist {
    /// Activity feed, newest first.
    pub fn activity(&self) -> Vec<Activity> {
        let mut out = Vec::new();
        for e in self.acl_entries() {
            let (author, at_ms, kind) = match &e.body {
                AclBody::Genesis { created_at_ms, .. } => {
                    (e.signer, *created_at_ms, ActivityKind::Created)
                }
                AclBody::Join { user, at_ms, .. } => (*user, *at_ms, ActivityKind::Joined),
                AclBody::Transfer { to, at_ms, .. } => (
                    e.signer,
                    *at_ms,
                    ActivityKind::OwnerChanged { to: *to, pseudo: self.pseudo_of(to) },
                ),
                AclBody::RevokeLinks { at_ms, .. } => {
                    (e.signer, *at_ms, ActivityKind::LinksRevoked)
                }
                AclBody::SetRole { user, role, at_ms, .. } => (
                    e.signer,
                    *at_ms,
                    ActivityKind::RoleChanged {
                        user: *user,
                        pseudo: self.pseudo_of(user),
                        role: *role,
                    },
                ),
            };
            out.push(Activity {
                id: format!("acl-{}", e.id()),
                author,
                author_pseudo: self.pseudo_of(&author),
                at_ms,
                kind,
                undo: None,
            });
        }

        let mut accepted: Vec<_> = self.accepted_updates().collect();
        accepted.sort_by_key(|u| (u.at_ms, u.peer, u.start));
        let doc = LoroDoc::new();
        let mut before = Snapshot::default();
        for u in accepted {
            if doc.import(&u.payload).is_err() {
                continue;
            }
            let after = snapshot(&doc);
            for (n, (kind, undo)) in diff(&before, &after).into_iter().enumerate() {
                // The very first edit sets the title: that is not a rename.
                out.push(Activity {
                    id: format!("u-{}-{}-{n}", u.peer, u.start),
                    author: *u.author(),
                    author_pseudo: self.pseudo_of(u.author()),
                    at_ms: u.at_ms,
                    kind,
                    undo,
                });
            }
            before = after;
        }
        out.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then(b.id.cmp(&a.id)));
        out
    }

    /// Current position of a list element, by its Loro key.
    pub fn position_of_key(
        &self,
        key: &str,
    ) -> Option<usize> {
        let list = self.doc().get_movable_list(TRACKS);
        (0..list.len()).find(|&i| match list.get(i) {
            Some(ValueOrContainer::Container(loro::Container::Map(m))) => m.id().to_string() == key,
            _ => false,
        })
    }
}

/// A playlist version: the state after an accepted update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub id: String,
    pub at_ms: u64,
    pub author: PublicKey,
    pub author_pseudo: Option<String>,
    pub title: String,
    pub track_count: usize,
}

/// Track in a version, with its element key and who had added it.
#[derive(Debug, Clone)]
pub struct VersionTrack {
    pub key: String,
    pub track: TrackRef,
    pub added_by: Option<String>,
}

fn version_tracks(doc: &LoroDoc) -> Vec<VersionTrack> {
    let list = doc.get_movable_list(TRACKS);
    (0..list.len())
        .filter_map(|i| match list.get(i)? {
            ValueOrContainer::Container(loro::Container::Map(m)) => {
                let v = m.get_deep_value();
                let track = track_ref_from_value(&v)?;
                let added_by = match &v {
                    LoroValue::Map(map) => match map.get("added_by") {
                        Some(LoroValue::String(s)) => Some(s.to_string()),
                        _ => None,
                    },
                    _ => None,
                };
                Some(VersionTrack { key: m.id().to_string(), track, added_by })
            }
            _ => None,
        })
        .collect()
}

impl SharedPlaylist {
    /// Accepted updates, in replay order.
    fn replay_order(&self) -> Vec<&crate::update::SignedUpdate> {
        let mut accepted: Vec<_> = self.accepted_updates().collect();
        accepted.sort_by_key(|u| (u.at_ms, u.peer, u.start));
        accepted
    }

    /// Successive versions, newest first.
    pub fn versions(&self) -> Vec<Version> {
        let doc = LoroDoc::new();
        let mut out = Vec::new();
        for u in self.replay_order() {
            if doc.import(&u.payload).is_err() {
                continue;
            }
            out.push(Version {
                id: format!("v-{}-{}", u.peer, u.start),
                at_ms: u.at_ms,
                author: *u.author(),
                author_pseudo: self.pseudo_of(u.author()),
                title: doc.get_text(TITLE).to_string(),
                track_count: doc.get_movable_list(TRACKS).len(),
            });
        }
        out.reverse();
        out
    }

    /// Title and tracks of a version.
    pub fn version_state(
        &self,
        id: &str,
    ) -> Option<(String, Vec<VersionTrack>)> {
        let doc = LoroDoc::new();
        for u in self.replay_order() {
            let _ = doc.import(&u.payload);
            if format!("v-{}-{}", u.peer, u.start) == id {
                return Some((doc.get_text(TITLE).to_string(), version_tracks(&doc)));
            }
        }
        None
    }

    /// Brings the playlist back to a version, through a new edit: tracks still
    /// present are moved, the others are re-added (with their author).
    pub fn restore(
        &mut self,
        id: &str,
    ) -> crate::Result<crate::update::SignedUpdate> {
        let (title, target) = self.version_state(id).ok_or(crate::Error::OutOfRange)?;
        let me = self.me_z32();
        self.edit(move |doc| {
            let text = doc.get_text(TITLE);
            if text.to_string() != title {
                text.update(&title, Default::default())
                    .map_err(|e| crate::Error::Loro(e.to_string()))?;
            }
            let list = doc.get_movable_list(TRACKS);
            let keys: std::collections::HashSet<&str> =
                target.iter().map(|t| t.key.as_str()).collect();
            // 1. Remove what did not exist in the version.
            for i in (0..list.len()).rev() {
                if let Some(ValueOrContainer::Container(loro::Container::Map(m))) = list.get(i)
                    && !keys.contains(m.id().to_string().as_str())
                {
                    list.delete(i, 1)?;
                }
            }
            // 2. Restore the order, re-creating tracks removed since.
            for (i, t) in target.iter().enumerate() {
                let at = (0..list.len()).find(|&k| match list.get(k) {
                    Some(ValueOrContainer::Container(loro::Container::Map(m))) => {
                        m.id().to_string() == t.key
                    }
                    _ => false,
                });
                match at {
                    Some(k) if k != i => list.mov(k, i.min(list.len() - 1))?,
                    Some(_) => {}
                    None => {
                        let map = list.insert_container(i.min(list.len()), loro::LoroMap::new())?;
                        crate::playlist::write_track(
                            &map,
                            &t.track,
                            t.added_by.as_deref().unwrap_or(&me),
                        )?;
                    }
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Identity;

    fn track(id: &str) -> TrackRef {
        let mut t = TrackRef::new(ProviderId::YtMusic, id);
        t.title = Some(id.into());
        t
    }

    #[test]
    fn artwork_travels_with_tracks() {
        let me = Identity::generate();
        let (mut pl, _, _) = SharedPlaylist::create(me, "Covers", None).unwrap();
        let mut t = track("a");
        t.artwork_url = Some("https://i.ytimg.com/vi/a/hqdefault.jpg".into());
        pl.push_track(&t).unwrap();
        pl.push_track(&track("b")).unwrap();
        let tracks = pl.tracks();
        assert_eq!(tracks[0].track.artwork_url, t.artwork_url);
        assert_eq!(tracks[1].track.artwork_url, None);
    }

    #[test]
    fn activity_lists_adds_moves_removes_and_renames() {
        let me = Identity::generate();
        let (mut pl, _, _) = SharedPlaylist::create(me, "Sunday", Some("Ines".into())).unwrap();
        pl.push_track(&track("a")).unwrap();
        pl.push_track(&track("b")).unwrap();
        pl.move_track(1, 0).unwrap();
        pl.remove_track(1).unwrap();
        pl.set_title("Sunday drive").unwrap();
        let kinds: Vec<_> = pl.activity().into_iter().map(|a| a.kind).collect();
        assert!(kinds.contains(&ActivityKind::Created));
        assert!(kinds.contains(&ActivityKind::Added(vec![track("a")])));
        assert!(kinds.contains(&ActivityKind::Moved { track: track("b"), from: 1, to: 0 }));
        assert!(kinds.contains(&ActivityKind::Removed(vec![track("a")])));
        assert!(
            kinds.contains(&ActivityKind::Renamed {
                old: "Sunday".into(),
                new: "Sunday drive".into()
            })
        );
        // The initial title is not a rename.
        assert_eq!(kinds.iter().filter(|k| matches!(k, ActivityKind::Renamed { .. })).count(), 1);
    }

    #[test]
    fn restores_an_earlier_version() {
        let me = Identity::generate();
        let (mut pl, _, _) = SharedPlaylist::create(me, "Sunday", None).unwrap();
        pl.push_track(&track("a")).unwrap();
        pl.push_track(&track("b")).unwrap();
        let versions = pl.versions();
        let two = versions[0].id.clone();
        assert_eq!(versions[0].track_count, 2);
        pl.remove_track(0).unwrap();
        pl.push_track(&track("c")).unwrap();
        pl.set_title("Other").unwrap();
        pl.restore(&two).unwrap();
        let ids: Vec<_> = pl.tracks().into_iter().map(|t| t.track.id).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(pl.view().title, "Sunday");
    }
}
