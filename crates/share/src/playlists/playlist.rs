//! The shared document of a playlist.
//!
//! The visible state is a **pure function of two sets**: the member log entries
//! and the known signed updates. The Loro document is rebuilt only from updates
//! accepted by the log; the others stay in quarantine (they may become acceptable
//! when the entry authorising them arrives, for example their author's `Join`).
//! Two peers who know the same messages therefore have exactly the same document,
//! whatever order they received them in.
//!
//! ```text
//! Playlist (LoroDoc)
//!  ├─ title: Text
//!  ├─ description: Text
//!  ├─ meta: Map       { cover, created_at }
//!  └─ tracks: MovableList
//!       └─ Map { provider, id, isrc?, title, artist, duration_ms, added_by, added_at }
//! ```
//!
//! Members are not in the Loro document: they come from the signed log
//! ([`crate::acl`]), which no editor can modify.

use std::collections::BTreeMap;

use iroh_base::PublicKey;
use loro::{ExportMode, IdSpan, LoroDoc, LoroMap, LoroValue, ValueOrContainer};
use mixtape_core::TrackRef;

use crate::acl::{Acl, AclBody, AclEntry, Member, PlaylistId, Role, SignedCapability};
use crate::keys::Identity;
use crate::update::{SignedUpdate, peer_id_of};
use crate::{Error, Result, now_ms};

pub const TRACKS: &str = "tracks";
pub const TITLE: &str = "title";
pub const DESCRIPTION: &str = "description";
const META: &str = "meta";

/// A playlist track, with who added it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEntry {
    pub track: TrackRef,
    pub added_by: Option<PublicKey>,
    pub added_by_pseudo: Option<String>,
    pub added_at_ms: u64,
    /// Original reference (`spotify:ID`) of an imported track.
    pub origin: Option<String>,
}

/// Why a signed update is not applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// Its author is not (yet) a member: it may be waiting for their `Join`.
    NotMember,
    /// Its author is a reader.
    ReadOnly,
    /// Its author was revoked or demoted before these operations.
    Revoked,
    /// It depends on missing or rejected operations.
    MissingDependencies,
}

/// A rejected or pending update, for the Conflicts screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub author: PublicKey,
    pub author_pseudo: Option<String>,
    pub device: PublicKey,
    pub operations: u32,
    pub reason: RejectReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    /// Only invited people see it.
    #[default]
    Private,
    /// Friends can find and join it.
    Friends,
    /// Anyone with the link can join.
    Link,
}

/// Playlist settings, kept in the document (synchronized).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSettings {
    pub visibility: Visibility,
    /// Cover colour (RGB), otherwise taken from the title.
    pub color: Option<u32>,
    /// Cover image (PNG or JPEG, small).
    pub cover: Option<Vec<u8>>,
    pub editors_can_add: bool,
    pub allow_duplicates: bool,
}

impl Default for PlaylistSettings {
    fn default() -> Self {
        Self {
            visibility: Visibility::Private,
            color: None,
            cover: None,
            editors_can_add: true,
            allow_duplicates: false,
        }
    }
}

/// Readable snapshot of a playlist, without any Loro type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistView {
    pub id: PlaylistId,
    pub title: String,
    pub description: String,
    pub created_at_ms: u64,
    /// Where the playlist comes from (`spotify-import`, …), if it was imported.
    pub origin: Option<String>,
    pub tracks: Vec<TrackEntry>,
    pub members: Vec<Member>,
    pub my_role: Option<Role>,
    /// Current owner (after any transfer).
    pub owner: PublicKey,
    pub settings: PlaylistSettings,
    pub devices: Vec<(PublicKey, PublicKey)>,
    pub rejections: Vec<Rejection>,
}

#[derive(Debug)]
pub struct SharedPlaylist {
    id: PlaylistId,
    me: Identity,
    acl_entries: BTreeMap<String, AclEntry>,
    /// All updates with a valid signature, accepted or not.
    updates: BTreeMap<(u64, i32), SignedUpdate>,
    acl: Acl,
    doc: LoroDoc,
}

impl SharedPlaylist {
    /// Creates a playlist of which `me` is the owner.
    pub fn create(
        me: Identity,
        title: &str,
        pseudo: Option<String>,
    ) -> Result<(Self, AclEntry, SignedUpdate)> {
        let id = PlaylistId::new(me.user());
        let genesis = AclEntry::sign(
            AclBody::Genesis {
                playlist: id,
                pseudo,
                created_at_ms: now_ms(),
                device: me.cert().clone(),
            },
            me.user_secret(),
        );
        let mut pl = Self::from_parts(id, me, [genesis.clone()], [])?;
        let update = pl.edit(|doc| {
            doc.get_text(TITLE)
                .update(title, Default::default())
                .map_err(|e| Error::Loro(e.to_string()))?;
            doc.get_map(META).insert("created_at", now_ms() as i64)?;
            Ok(())
        })?;
        Ok((pl, genesis, update))
    }

    /// Rebuilds a playlist from messages already received (disk, network).
    /// Invalid messages are ignored.
    pub fn from_parts(
        id: PlaylistId,
        me: Identity,
        acl: impl IntoIterator<Item = AclEntry>,
        updates: impl IntoIterator<Item = SignedUpdate>,
    ) -> Result<Self> {
        let mut pl = Self {
            id,
            acl: Acl::compute(id, []),
            me,
            acl_entries: BTreeMap::new(),
            updates: BTreeMap::new(),
            doc: LoroDoc::new(),
        };
        for e in acl {
            if e.verify(&id).is_ok() {
                pl.acl_entries.insert(e.id(), e);
            }
        }
        for u in updates {
            if u.verify(&id).is_ok() {
                pl.updates.insert((u.peer, u.start), u);
            }
        }
        pl.rebuild()?;
        Ok(pl)
    }

    pub fn id(&self) -> &PlaylistId {
        &self.id
    }

    pub fn acl(&self) -> &Acl {
        &self.acl
    }

    pub fn my_role(&self) -> Option<Role> {
        self.acl.role(&self.me.user())
    }

    fn my_peer(&self) -> u64 {
        peer_id_of(&self.me.device())
    }

    /// Recomputes the log, then the document, from scratch.
    fn rebuild(&mut self) -> Result<()> {
        self.acl = Acl::compute(self.id, self.acl_entries.values());
        let doc = LoroDoc::new();
        doc.set_record_timestamp(false);
        doc.set_peer_id(self.my_peer())?;
        let accepted: Vec<Vec<u8>> = self
            .updates
            .values()
            .filter(|u| self.reject_reason(u).is_none())
            .map(|u| u.payload.clone())
            .collect();
        if !accepted.is_empty() {
            doc.import_batch(&accepted)?;
        }
        self.doc = doc;
        Ok(())
    }

    /// Rejection reason from the log alone (without dependencies).
    fn reject_reason(
        &self,
        u: &SignedUpdate,
    ) -> Option<RejectReason> {
        match self.acl.role_for_ops(u.author(), u.peer, u.start) {
            Some(r) if r.can_edit() => None,
            Some(_) => Some(RejectReason::ReadOnly),
            None if self.acl_entries.values().any(|e| match &e.body {
                AclBody::Join { user, .. } | AclBody::SetRole { user, .. } => user == u.author(),
                _ => false,
            }) =>
            {
                Some(RejectReason::Revoked)
            }
            None => Some(RejectReason::NotMember),
        }
    }

    /// Adds log entries. Returns those that were new.
    pub fn ingest_acl(
        &mut self,
        entries: impl IntoIterator<Item = AclEntry>,
    ) -> Result<Vec<AclEntry>> {
        let mut fresh = Vec::new();
        for e in entries {
            let key = e.id();
            if self.acl_entries.contains_key(&key) || e.verify(&self.id).is_err() {
                continue;
            }
            self.acl_entries.insert(key, e.clone());
            fresh.push(e);
        }
        if !fresh.is_empty() {
            self.rebuild()?;
        }
        Ok(fresh)
    }

    /// Adds signed updates. Returns those that were new and valid (to relay),
    /// whether applied or quarantined.
    pub fn ingest_updates(
        &mut self,
        updates: impl IntoIterator<Item = SignedUpdate>,
    ) -> Result<Vec<SignedUpdate>> {
        let mut fresh = Vec::new();
        let mut to_import = Vec::new();
        let mut batch = std::collections::HashSet::new();
        for u in updates {
            let key = (u.peer, u.start);
            if self.updates.contains_key(&key) || !batch.insert(key) {
                continue;
            }
            if u.verify(&self.id).is_err() {
                continue;
            }
            // An honest peer never sends back our own PeerID with different content:
            // we ignore anything claiming to come from us.
            if u.peer == self.my_peer() {
                continue;
            }
            if self.reject_reason(&u).is_none() {
                to_import.push(u.payload.clone());
            }
            fresh.push(u);
        }
        // Import first: an update that does not apply is not kept (otherwise the
        // version vector would announce it, and nobody would send it again).
        if !to_import.is_empty() {
            self.doc.import_batch(&to_import)?;
        }
        for u in &fresh {
            self.updates.insert((u.peer, u.start), u.clone());
        }
        Ok(fresh)
    }

    pub fn me_z32(&self) -> String {
        self.me.user().to_z32()
    }

    /// Applies a local change and returns the signed update to broadcast.
    pub fn edit(
        &mut self,
        f: impl FnOnce(&LoroDoc) -> Result<()>,
    ) -> Result<SignedUpdate> {
        let peer = self.my_peer();
        let start = self.doc.oplog_vv().get(&peer).copied().unwrap_or(0);
        let stored_end = self
            .updates
            .range((peer, i32::MIN)..=(peer, i32::MAX))
            .map(|(_, u)| u.end)
            .max()
            .unwrap_or(0);
        if stored_end != start {
            // Some of our own operations were not applied (past revocation): writing
            // would reuse their counters.
            return Err(Error::Forbidden("incomplete local history"));
        }
        match self.acl.role_for_ops(&self.me.user(), peer, start) {
            Some(r) if r.can_edit() => {}
            _ => return Err(Error::Forbidden("reader role")),
        }
        f(&self.doc)?;
        self.doc.commit();
        let end = self.doc.oplog_vv().get(&peer).copied().unwrap_or(0);
        if end == start {
            return Err(Error::Loro("no operation produced".into()));
        }
        let payload = self
            .doc
            .export(ExportMode::updates_in_range(vec![IdSpan::new(peer, start, end)]))
            .map_err(|e| Error::Loro(e.to_string()))?;
        let update = SignedUpdate::sign(
            self.id,
            self.me.cert().clone(),
            self.me.device_secret(),
            start,
            end,
            payload,
        );
        self.updates.insert((peer, start), update.clone());
        Ok(update)
    }

    pub fn set_title(
        &mut self,
        title: &str,
    ) -> Result<SignedUpdate> {
        let title = title.to_owned();
        self.edit(move |doc| {
            doc.get_text(TITLE)
                .update(&title, Default::default())
                .map_err(|e| Error::Loro(e.to_string()))
        })
    }

    pub fn set_description(
        &mut self,
        text: &str,
    ) -> Result<SignedUpdate> {
        let text = text.to_owned();
        self.edit(move |doc| {
            doc.get_text(DESCRIPTION)
                .update(&text, Default::default())
                .map_err(|e| Error::Loro(e.to_string()))
        })
    }

    /// Records the playlist's origin (import) in its metadata.
    pub fn set_origin(
        &mut self,
        origin: &str,
    ) -> Result<SignedUpdate> {
        let origin = origin.to_owned();
        self.edit(move |doc| {
            doc.get_map(META).insert("origin", origin.as_str())?;
            Ok(())
        })
    }

    /// Adds several tracks at the end, in a single signed update. Each track may keep
    /// its original reference (`spotify:ID`).
    pub fn push_tracks(
        &mut self,
        tracks: &[(TrackRef, Option<String>)],
    ) -> Result<SignedUpdate> {
        if tracks.iter().any(|(t, _)| !t.provider.is_shareable()) {
            return Err(Error::Forbidden("a local file cannot be shared"));
        }
        let me = self.me.user().to_z32();
        let tracks = tracks.to_vec();
        self.edit(move |doc| {
            let list = doc.get_movable_list(TRACKS);
            for (track, origin) in tracks {
                let map = list.insert_container(list.len(), LoroMap::new())?;
                write_track(&map, &track, &me)?;
                if let Some(o) = origin {
                    map.insert("origin", o.as_str())?;
                }
            }
            Ok(())
        })
    }

    pub fn push_track(
        &mut self,
        track: &TrackRef,
    ) -> Result<SignedUpdate> {
        let len = self.doc.get_movable_list(TRACKS).len();
        self.insert_track(len, track)
    }

    /// Whether this track is already in the playlist.
    pub fn contains(
        &self,
        track: &TrackRef,
    ) -> bool {
        self.tracks().iter().any(|t| t.track.same_track(track))
    }

    /// Checks that tracks can be added (editors' rights, duplicates).
    pub fn check_add(
        &self,
        tracks: &[TrackRef],
    ) -> Result<()> {
        let st = self.settings();
        if self.my_role() == Some(Role::Editor) && !st.editors_can_add {
            return Err(Error::Forbidden("the owner does not allow additions"));
        }
        if !st.allow_duplicates && tracks.iter().any(|t| self.contains(t)) {
            return Err(Error::Forbidden("track already in the playlist"));
        }
        Ok(())
    }

    pub fn insert_track(
        &mut self,
        pos: usize,
        track: &TrackRef,
    ) -> Result<SignedUpdate> {
        if !track.provider.is_shareable() {
            return Err(Error::Forbidden("a local file cannot be shared"));
        }
        let me = self.me.user().to_z32();
        let track = track.clone();
        self.edit(move |doc| {
            let list = doc.get_movable_list(TRACKS);
            if pos > list.len() {
                return Err(Error::OutOfRange);
            }
            let map = list.insert_container(pos, LoroMap::new())?;
            write_track(&map, &track, &me)
        })
    }

    pub fn remove_track(
        &mut self,
        pos: usize,
    ) -> Result<SignedUpdate> {
        self.edit(move |doc| {
            let list = doc.get_movable_list(TRACKS);
            if pos >= list.len() {
                return Err(Error::OutOfRange);
            }
            list.delete(pos, 1)?;
            Ok(())
        })
    }

    pub fn move_track(
        &mut self,
        from: usize,
        to: usize,
    ) -> Result<SignedUpdate> {
        self.edit(move |doc| {
            let list = doc.get_movable_list(TRACKS);
            if from >= list.len() || to >= list.len() {
                return Err(Error::OutOfRange);
            }
            list.mov(from, to)?;
            Ok(())
        })
    }

    /// Issues an invitation capability (owner only).
    pub fn invite(
        &self,
        role: Role,
        ttl_ms: u64,
        single_use: bool,
    ) -> Result<SignedCapability> {
        if self.me.user() != self.acl.owner() {
            return Err(Error::Forbidden("only the owner can invite"));
        }
        SignedCapability::issue(
            self.me.user_secret(),
            self.id,
            role,
            now_ms().saturating_add(ttl_ms),
            single_use,
        )
    }

    /// Whether someone else already arrived with this single-use capability.
    pub fn spent_by_other(
        &self,
        capability: &SignedCapability,
        user: &PublicKey,
    ) -> bool {
        capability.capability.single_use
            && self.acl_entries.values().any(|e| {
                matches!(&e.body, AclBody::Join { user: u, capability: c, .. }
                    if c == capability && u != user)
            })
    }

    /// Whether the owner took this user's membership away.
    pub fn is_removed(
        &self,
        user: &PublicKey,
    ) -> bool {
        self.acl.role(user).is_none()
            && self
                .acl_entries
                .values()
                .any(|e| matches!(&e.body, AclBody::SetRole { user: u, .. } if u == user))
    }

    /// Entries showing a removed user that they are no longer a member (empty for anyone
    /// else). They carry the owner's signatures, so the user can check them.
    pub fn removal_proof(
        &self,
        user: &PublicKey,
    ) -> Vec<AclEntry> {
        if !self.is_removed(user) {
            return Vec::new();
        }
        self.acl_entries
            .values()
            .filter(|e| match &e.body {
                AclBody::SetRole { user: u, .. } => u == user,
                AclBody::Transfer { .. } => true,
                _ => false,
            })
            .cloned()
            .collect()
    }

    /// Owner only: names whoever arrived with a single-use capability, so that a later
    /// arrival with the same one cannot take their place. Returns the new entries, to
    /// broadcast (none for other members, or when everyone is already named).
    pub fn confirm_single_use(&mut self) -> Result<Vec<AclEntry>> {
        if self.me.user() != self.acl.owner() {
            return Ok(Vec::new());
        }
        let mut named = std::collections::HashSet::new();
        let mut arrivals: BTreeMap<String, Vec<PublicKey>> = BTreeMap::new();
        for e in self.acl_entries.values() {
            match &e.body {
                AclBody::SetRole { user, .. } => {
                    named.insert(*user);
                }
                AclBody::Join { user, capability, .. } if capability.capability.single_use => {
                    arrivals.entry(capability.capability.nonce.clone()).or_default().push(*user);
                }
                _ => {}
            }
        }
        let mut fresh = Vec::new();
        for users in arrivals.into_values() {
            if users.iter().any(|u| named.contains(u)) {
                continue;
            }
            // The same choice as the member log makes without a confirmation.
            let Some(winner) = users.into_iter().min_by_key(|u| *u.as_bytes()) else {
                continue;
            };
            if let Some(role) = self.acl.role(&winner)
                && role != Role::Owner
            {
                fresh.push(self.set_role(winner, Some(role))?);
                named.insert(winner);
            }
        }
        Ok(fresh)
    }

    /// `Join` entry that the arrival signs with the received capability.
    pub fn join_entry(
        me: &Identity,
        capability: SignedCapability,
        pseudo: Option<String>,
    ) -> AclEntry {
        AclEntry::sign(
            AclBody::Join {
                playlist: capability.capability.playlist,
                user: me.user(),
                pseudo,
                capability,
                device: me.cert().clone(),
                at_ms: now_ms(),
            },
            me.user_secret(),
        )
    }

    /// Changes a member's role, or revokes it (`None`). The cutoff freezes what this
    /// owner has already seen of their devices: those edits stay.
    pub fn set_role(
        &mut self,
        user: PublicKey,
        role: Option<Role>,
    ) -> Result<AclEntry> {
        if self.me.user() != self.acl.owner() {
            return Err(Error::Forbidden("only the owner changes roles"));
        }
        if role == Some(Role::Owner) {
            return Err(Error::Forbidden("the owner role cannot be delegated"));
        }
        let mut cutoff = BTreeMap::new();
        for u in self.updates.values().filter(|u| u.author() == &user) {
            let e = cutoff.entry(u.peer.to_string()).or_insert(0);
            *e = (*e).max(u.end);
        }
        let entry = AclEntry::sign(
            AclBody::SetRole {
                playlist: self.id,
                user,
                role,
                seq: self.acl.next_seq(),
                cutoff,
                at_ms: now_ms(),
            },
            self.me.user_secret(),
        );
        self.ingest_acl([entry.clone()])?;
        Ok(entry)
    }

    /// Transfers ownership to a member (owner only).
    pub fn transfer(
        &mut self,
        to: PublicKey,
    ) -> Result<AclEntry> {
        if self.me.user() != self.acl.owner() {
            return Err(Error::Forbidden("only the owner transfers the playlist"));
        }
        if self.acl.role(&to).is_none() {
            return Err(Error::Forbidden("the recipient must be a member"));
        }
        let entry = AclEntry::sign(
            AclBody::Transfer {
                playlist: self.id,
                to,
                seq: self.acl.next_seq(),
                at_ms: now_ms(),
            },
            self.me.user_secret(),
        );
        self.ingest_acl([entry.clone()])?;
        Ok(entry)
    }

    /// Revokes the links issued so far; current members remain.
    pub fn revoke_links(&mut self) -> Result<AclEntry> {
        if self.me.user() != self.acl.owner() {
            return Err(Error::Forbidden("only the owner revokes links"));
        }
        let keep: Vec<PublicKey> = self.acl.members().iter().map(|m| m.user).collect();
        let now = now_ms();
        let entry = AclEntry::sign(
            AclBody::RevokeLinks {
                playlist: self.id,
                before_ms: now,
                keep,
                seq: self.acl.next_seq(),
                at_ms: now,
            },
            self.me.user_secret(),
        );
        self.ingest_acl([entry.clone()])?;
        Ok(entry)
    }

    /// Playlist settings (document metadata).
    pub fn settings(&self) -> PlaylistSettings {
        let meta = self.doc.get_map(META);
        let s = |k: &str| match meta.get(k) {
            Some(ValueOrContainer::Value(LoroValue::String(v))) => Some(v.to_string()),
            _ => None,
        };
        let b = |k: &str, default: bool| match meta.get(k) {
            Some(ValueOrContainer::Value(LoroValue::Bool(v))) => v,
            _ => default,
        };
        PlaylistSettings {
            visibility: match s("visibility").as_deref() {
                Some("friends") => Visibility::Friends,
                Some("link") => Visibility::Link,
                _ => Visibility::Private,
            },
            color: match meta.get("color") {
                Some(ValueOrContainer::Value(LoroValue::I64(c))) => Some(c as u32),
                _ => None,
            },
            cover: match meta.get("cover") {
                Some(ValueOrContainer::Value(LoroValue::Binary(c))) => Some(c.to_vec()),
                _ => None,
            },
            editors_can_add: b("editors_can_add", true),
            allow_duplicates: b("allow_duplicates", false),
        }
    }

    /// Changes the settings (owner only; an editor sees them read-only).
    pub fn set_settings(
        &mut self,
        settings: &PlaylistSettings,
    ) -> Result<SignedUpdate> {
        if self.me.user() != self.acl.owner() {
            return Err(Error::Forbidden("only the owner changes settings"));
        }
        let st = settings.clone();
        self.edit(move |doc| {
            let meta = doc.get_map(META);
            meta.insert(
                "visibility",
                match st.visibility {
                    Visibility::Private => "private",
                    Visibility::Friends => "friends",
                    Visibility::Link => "link",
                },
            )?;
            match st.color {
                Some(c) => meta.insert("color", c as i64)?,
                None => {
                    let _ = meta.delete("color");
                }
            }
            match &st.cover {
                Some(bytes) => meta.insert("cover", LoroValue::Binary(bytes.clone().into()))?,
                None => {
                    let _ = meta.delete("cover");
                }
            }
            meta.insert("editors_can_add", st.editors_can_add)?;
            meta.insert("allow_duplicates", st.allow_duplicates)?;
            Ok(())
        })
    }

    /// Version vector of the signed messages held: PeerID → end of the last interval.
    pub fn version_vector(&self) -> BTreeMap<u64, i32> {
        let mut vv = BTreeMap::new();
        for u in self.updates.values() {
            let e = vv.entry(u.peer).or_insert(0);
            *e = (*e).max(u.end);
        }
        vv
    }

    /// Updates a peer with vector `theirs` does not have yet.
    pub fn missing_for(
        &self,
        theirs: &BTreeMap<u64, i32>,
    ) -> Vec<SignedUpdate> {
        self.updates
            .values()
            .filter(|u| u.end > theirs.get(&u.peer).copied().unwrap_or(0))
            .cloned()
            .collect()
    }

    pub fn acl_entries(&self) -> impl Iterator<Item = &AclEntry> {
        self.acl_entries.values()
    }

    pub fn acl_ids(&self) -> Vec<String> {
        self.acl_entries.keys().cloned().collect()
    }

    pub fn updates(&self) -> impl Iterator<Item = &SignedUpdate> {
        self.updates.values()
    }

    /// Updates applied to the document (according to the member log).
    pub fn accepted_updates(&self) -> impl Iterator<Item = &SignedUpdate> {
        self.updates.values().filter(|u| self.reject_reason(u).is_none())
    }

    pub fn doc(&self) -> &LoroDoc {
        &self.doc
    }

    /// Undoes a change from the activity feed, through a new edit.
    pub fn undo(
        &mut self,
        undo: &crate::activity::Undo,
    ) -> Result<SignedUpdate> {
        use crate::activity::Undo;
        match undo {
            Undo::Rename(old) => self.set_title(old),
            Undo::MoveBack { key, to } => {
                let from = self.position_of_key(key).ok_or(Error::OutOfRange)?;
                let len = self.doc.get_movable_list(TRACKS).len();
                self.move_track(from, (*to).min(len.saturating_sub(1)))
            }
            Undo::Remove(keys) => {
                let mut positions: Vec<usize> =
                    keys.iter().filter_map(|k| self.position_of_key(k)).collect();
                if positions.is_empty() {
                    return Err(Error::OutOfRange);
                }
                positions.sort_unstable_by(|a, b| b.cmp(a));
                self.edit(move |doc| {
                    let list = doc.get_movable_list(TRACKS);
                    for p in positions {
                        list.delete(p, 1)?;
                    }
                    Ok(())
                })
            }
            Undo::Restore(tracks) => {
                if tracks.iter().any(|(_, t)| !t.provider.is_shareable()) {
                    return Err(Error::Forbidden("a local file cannot be shared"));
                }
                let me = self.me.user().to_z32();
                let tracks = tracks.clone();
                self.edit(move |doc| {
                    let list = doc.get_movable_list(TRACKS);
                    for (pos, track) in tracks {
                        let map = list.insert_container(pos.min(list.len()), LoroMap::new())?;
                        write_track(&map, &track, &me)?;
                    }
                    Ok(())
                })
            }
        }
    }

    /// Known devices: (device, user). These are the peers to reach.
    pub fn devices(&self) -> Vec<(PublicKey, PublicKey)> {
        let mut out: BTreeMap<[u8; 32], (PublicKey, PublicKey)> = BTreeMap::new();
        for cert in self
            .acl_entries
            .values()
            .filter_map(|e| e.device())
            .chain(self.updates.values().map(|u| &u.cert))
        {
            if self.acl.role(&cert.user).is_some() {
                out.insert(*cert.device.as_bytes(), (cert.device, cert.user));
            }
        }
        out.into_values().collect()
    }

    /// Full document value: two converged peers have the same one.
    /// Reading a root container makes it appear (empty) in the value, so all of
    /// them are touched first, to compare content rather than the history of reads.
    pub fn deep_value(&self) -> LoroValue {
        let _ = (
            self.doc.get_text(TITLE),
            self.doc.get_text(DESCRIPTION),
            self.doc.get_map(META),
            self.doc.get_movable_list(TRACKS),
        );
        self.doc.get_deep_value()
    }

    pub fn tracks(&self) -> Vec<TrackEntry> {
        let list = self.doc.get_movable_list(TRACKS);
        (0..list.len())
            .filter_map(|i| match list.get(i)? {
                ValueOrContainer::Container(loro::Container::Map(m)) => Some(m.get_deep_value()),
                _ => None,
            })
            .filter_map(|v| self.track_from_value(&v))
            .collect()
    }

    fn track_from_value(
        &self,
        v: &LoroValue,
    ) -> Option<TrackEntry> {
        let LoroValue::Map(map) = v else { return None };
        let s = |k: &str| match map.get(k) {
            Some(LoroValue::String(s)) => Some(s.to_string()),
            _ => None,
        };
        let n = |k: &str| match map.get(k) {
            Some(LoroValue::I64(n)) => Some(*n),
            _ => None,
        };
        let track = crate::activity::track_ref_from_value(v)?;
        let added_by = s("added_by").and_then(|z| PublicKey::from_z32(&z).ok());
        Some(TrackEntry {
            added_by_pseudo: added_by.and_then(|k| self.acl.pseudo(&k).map(str::to_owned)),
            added_by,
            added_at_ms: n("added_at").unwrap_or(0) as u64,
            origin: s("origin"),
            track,
        })
    }

    /// Rejected or pending updates.
    pub fn rejections(&self) -> Vec<Rejection> {
        let vv = self.doc.oplog_vv();
        let mut out = Vec::new();
        for u in self.updates.values() {
            let reason = self.reject_reason(u).or_else(|| {
                (vv.get(&u.peer).copied().unwrap_or(0) < u.end)
                    .then_some(RejectReason::MissingDependencies)
            });
            if let Some(reason) = reason {
                out.push(Rejection {
                    author: *u.author(),
                    author_pseudo: self.acl.pseudo(u.author()).map(str::to_owned),
                    device: u.cert.device,
                    operations: (u.end - u.start) as u32,
                    reason,
                });
            }
        }
        out
    }

    pub fn view(&self) -> PlaylistView {
        PlaylistView {
            id: self.id,
            title: self.doc.get_text(TITLE).to_string(),
            description: self.doc.get_text(DESCRIPTION).to_string(),
            created_at_ms: self.acl.created_at_ms(),
            origin: match self.doc.get_map(META).get("origin") {
                Some(ValueOrContainer::Value(LoroValue::String(s))) => Some(s.to_string()),
                _ => None,
            },
            tracks: self.tracks(),
            members: self.acl.members(),
            my_role: self.my_role(),
            owner: self.acl.owner(),
            settings: self.settings(),
            devices: self.devices(),
            rejections: self.rejections(),
        }
    }

    /// A user's pseudo according to the log.
    pub fn pseudo_of(
        &self,
        user: &PublicKey,
    ) -> Option<String> {
        self.acl.pseudo(user).map(str::to_owned)
    }
}

pub fn write_track(
    map: &LoroMap,
    track: &TrackRef,
    me: &str,
) -> Result<()> {
    map.insert("provider", track.provider.as_str())?;
    map.insert("id", track.id.as_str())?;
    if let Some(isrc) = &track.isrc {
        map.insert("isrc", isrc.as_str())?;
    }
    if let Some(t) = &track.title {
        map.insert("title", t.as_str())?;
    }
    if let Some(a) = &track.artist {
        map.insert("artist", a.as_str())?;
    }
    if let Some(d) = track.duration_ms {
        map.insert("duration_ms", d as i64)?;
    }
    if let Some(a) = &track.artwork_url {
        map.insert("artwork_url", a.as_str())?;
    }
    map.insert("added_by", me)?;
    map.insert("added_at", now_ms() as i64)?;
    Ok(())
}
