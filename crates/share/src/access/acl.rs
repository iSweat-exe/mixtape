//! Playlist id, roles, signed capabilities and the member log.
//!
//! Nobody enforces roles without a server: every peer checks them. So that all
//! honest peers reach the same result, the member state is a **pure function of
//! the set of known signed entries**, independent of arrival order and of the
//! local clock:
//!
//! 1. The owner is fixed by the playlist id (their user key is part of it) and cannot change.
//! 2. A `Join` grants the capability's role at base (number 0), if it is signed by
//!    the arrival and the capability is signed by the owner. Expiry is checked by
//!    the device that welcomes the arrival, at that moment; afterwards the entry
//!    holds for everyone.
//! 3. A single-use capability used by several arrivals counts for one of them only: the
//!    one the owner confirmed first (a `SetRole`, rule 4), and failing any confirmation
//!    the one with the smallest key (byte by byte).
//! 4. An owner's `SetRole` carries an increasing number and a **cutoff**: for each
//!    device of the member, the last Loro counter the owner had seen. An update from
//!    device `p` starting at counter `s` is judged on the assignment with the
//!    highest number whose cutoff for `p` is `<= s`. Edits made before a revocation
//!    (or a demotion) thus stay valid for everyone; those made after are rejected
//!    everywhere, whatever the arrival order of messages.
//! 5. With equal numbers, the entry whose (hashed) id is greatest wins.
//! 6. Ownership is transferred by a `Transfer` entry signed by the current owner
//!    (a chain ordered by number). The former owner stays an editor; links they
//!    issued before the transfer remain valid.
//! 7. The owner's `RevokeLinks` invalidates links issued before a date: an arrival
//!    through such a link no longer counts, except for members already there (the
//!    `keep` list).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::str::FromStr;

use iroh_base::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

use crate::codec;
use crate::keys::DeviceCert;
use crate::{Error, Result};

/// Identifier of a shared playlist: the owner's user key and a random nonce. It is
/// self-certifying: any peer knows who owns it without asking anyone.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlaylistId {
    pub owner: PublicKey,
    pub nonce: [u8; 16],
}

impl PlaylistId {
    pub fn new(owner: PublicKey) -> Self {
        Self { owner, nonce: codec::random() }
    }

    pub fn file_stem(&self) -> String {
        format!("{}-{}", self.owner.to_z32(), codec::hex(&self.nonce))
    }
}

impl fmt::Display for PlaylistId {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{}.{}", self.owner.to_z32(), codec::hex(&self.nonce))
    }
}

impl fmt::Debug for PlaylistId {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "PlaylistId({}…{})", self.owner.fmt_short(), &codec::hex(&self.nonce)[..6])
    }
}

impl FromStr for PlaylistId {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let bad = || Error::BadInvite(format!("unreadable playlist id: {s}"));
        let (owner, nonce) = s.split_once('.').ok_or_else(bad)?;
        let owner = PublicKey::from_z32(owner).map_err(|_| bad())?;
        let nonce = data_encoding::HEXLOWER.decode(nonce.as_bytes()).map_err(|_| bad())?;
        Ok(Self { owner, nonce: nonce.try_into().map_err(|_| bad())? })
    }
}

impl Serialize for PlaylistId {
    fn serialize<S: serde::Serializer>(
        &self,
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for PlaylistId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// Role of a member. Order matters: `Reader < Editor < Owner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// View and listen, without modifying.
    Reader,
    /// Add, remove and reorder tracks; change the title.
    Editor,
    /// Everything: invite, change roles, delete the playlist.
    Owner,
}

impl Role {
    pub fn can_edit(self) -> bool {
        self >= Role::Editor
    }
}

/// Right to enter a playlist, granted by the owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    pub playlist: PlaylistId,
    pub role: Role,
    /// End of validity, in Unix milliseconds.
    pub expires_at_ms: u64,
    pub single_use: bool,
    /// Distinguishes two otherwise identical capabilities (and is the key for single use).
    pub nonce: String,
    pub issuer: PublicKey,
    /// Issue date (revocation of links issued before a date).
    #[serde(default)]
    pub issued_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCapability {
    pub capability: Capability,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

impl SignedCapability {
    /// Issues a capability. The member log decides whether the issuer really was
    /// the owner (see [`Acl::compute`]).
    pub fn issue(
        owner: &SecretKey,
        playlist: PlaylistId,
        role: Role,
        expires_at_ms: u64,
        single_use: bool,
    ) -> Result<Self> {
        if role == Role::Owner {
            return Err(Error::Forbidden("the owner role cannot be delegated"));
        }
        let capability = Capability {
            playlist,
            role,
            expires_at_ms,
            single_use,
            nonce: codec::hex(&codec::random::<12>()),
            issuer: owner.public(),
            issued_at_ms: crate::now_ms(),
        };
        let signature = owner.sign(&codec::signing_bytes("capability", &capability));
        Ok(Self { capability, signature })
    }

    /// Signature only: not the expiry (which depends on the clock) nor the issuer's
    /// right (which depends on the log: see [`Acl::compute`]).
    pub fn verify(
        &self,
        playlist: &PlaylistId,
    ) -> Result<()> {
        let c = &self.capability;
        if &c.playlist != playlist {
            return Err(Error::BadInvite("capability for another playlist".into()));
        }
        if c.role == Role::Owner {
            return Err(Error::BadInvite("the owner role cannot be delegated".into()));
        }
        c.issuer
            .verify(&codec::signing_bytes("capability", c), &self.signature)
            .map_err(|_| Error::BadSignature)
    }

    pub fn is_expired(
        &self,
        now_ms: u64,
    ) -> bool {
        now_ms >= self.capability.expires_at_ms
    }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AclBody {
    /// Playlist creation, signed by the owner (carries their pseudo).
    Genesis {
        playlist: PlaylistId,
        pseudo: Option<String>,
        created_at_ms: u64,
        /// Device that created the playlist: first peer to reach.
        device: DeviceCert,
    },
    /// A member's arrival through a capability, signed by the arrival.
    Join {
        playlist: PlaylistId,
        user: PublicKey,
        pseudo: Option<String>,
        capability: SignedCapability,
        /// The arrival's device, so other peers can reach it.
        device: DeviceCert,
        /// Arrival time declared by the arrival (display only).
        #[serde(default)]
        at_ms: u64,
    },
    /// Role change or revocation (`role: None`), signed by the owner.
    SetRole {
        playlist: PlaylistId,
        user: PublicKey,
        role: Option<Role>,
        seq: u64,
        /// Device (Loro PeerID, as text) → first counter subject to the new role.
        cutoff: BTreeMap<String, i32>,
        /// Time of the change (display only).
        #[serde(default)]
        at_ms: u64,
    },
    /// Ownership transfer, signed by the current owner.
    Transfer { playlist: PlaylistId, to: PublicKey, seq: u64, at_ms: u64 },
    /// Revocation of links issued before `before_ms`; members in `keep` remain.
    RevokeLinks { playlist: PlaylistId, before_ms: u64, keep: Vec<PublicKey>, seq: u64, at_ms: u64 },
}

impl AclBody {
    fn playlist(&self) -> &PlaylistId {
        match self {
            AclBody::Genesis { playlist, .. }
            | AclBody::Join { playlist, .. }
            | AclBody::SetRole { playlist, .. }
            | AclBody::Transfer { playlist, .. }
            | AclBody::RevokeLinks { playlist, .. } => playlist,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclEntry {
    pub body: AclBody,
    pub signer: PublicKey,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

impl AclEntry {
    pub fn sign(
        body: AclBody,
        key: &SecretKey,
    ) -> Self {
        let signature = key.sign(&codec::signing_bytes("acl", &body));
        Self { body, signer: key.public(), signature }
    }

    /// Stable digest of the entry: used to deduplicate and break ties.
    pub fn id(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(&codec::signing_bytes("acl", &self.body));
        h.update(&self.signature.to_bytes());
        codec::hex(&h.finalize().as_bytes()[..16])
    }

    /// Device announced by the entry, if any.
    pub fn device(&self) -> Option<&DeviceCert> {
        match &self.body {
            AclBody::Genesis { device, .. } | AclBody::Join { device, .. } => Some(device),
            _ => None,
        }
    }

    /// Intrinsic validity: signature, and a signer allowed for this entry type.
    pub fn verify(
        &self,
        playlist: &PlaylistId,
    ) -> Result<()> {
        if self.body.playlist() != playlist {
            return Err(Error::Protocol("entry for another playlist".into()));
        }
        self.signer
            .verify(&codec::signing_bytes("acl", &self.body), &self.signature)
            .map_err(|_| Error::BadSignature)?;
        if let Some(cert) = self.device() {
            cert.verify()?;
            if cert.user != self.signer {
                return Err(Error::Protocol("device of another user".into()));
            }
        }
        match &self.body {
            // The creator is fixed by the id; the owner's other entries are judged
            // by `Acl::compute` (the transfer chain).
            AclBody::Genesis { .. } if self.signer != playlist.owner => {
                Err(Error::Forbidden("entry reserved for the owner"))
            }
            AclBody::Join { user, capability, .. } => {
                if &self.signer != user {
                    return Err(Error::BadSignature);
                }
                capability.verify(playlist)
            }
            _ => Ok(()),
        }
    }
}

/// A role assignment, after resolving the rules above.
#[derive(Debug, Clone)]
struct Assignment {
    role: Option<Role>,
    seq: u64,
    tiebreak: String,
    cutoff: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub user: PublicKey,
    pub role: Role,
    pub pseudo: Option<String>,
}

/// An owner in the chain: from which number, and until when (time of the next
/// transfer) their links remain validly issued.
#[derive(Debug, Clone)]
struct OwnerSpan {
    key: PublicKey,
    from_seq: u64,
    until_ms: u64,
}

/// Member state, computed from a set of entries.
#[derive(Debug, Clone)]
pub struct Acl {
    playlist: PlaylistId,
    owners: Vec<OwnerSpan>,
    assignments: HashMap<PublicKey, Vec<Assignment>>,
    pseudos: HashMap<PublicKey, String>,
    created_at_ms: u64,
    max_seq: u64,
    revoked_before_ms: u64,
}

impl Acl {
    /// `entries` must only contain entries already verified.
    #[allow(
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "single computation of the rights history; the owner list always contains the creator"
    )]
    pub fn compute<'a>(
        playlist: PlaylistId,
        entries: impl IntoIterator<Item = &'a AclEntry>,
    ) -> Self {
        let mut assignments: HashMap<PublicKey, Vec<Assignment>> = HashMap::new();
        let mut pseudos = HashMap::new();
        let mut created_at_ms = 0;
        // Single use: nonce -> (rank, winning key, assignment).
        type Rank = (u64, [u8; 32]);
        let mut single_use: HashMap<String, (Rank, PublicKey, Assignment)> = HashMap::new();

        let mut sorted: Vec<&AclEntry> = entries.into_iter().collect();
        sorted.sort_by_key(|e| e.id());
        sorted.dedup_by_key(|e| e.id());

        // Owner chain: transfers by increasing number, each valid only if signed
        // by the current owner.
        let mut transfers: Vec<(&AclEntry, PublicKey, u64, u64)> = sorted
            .iter()
            .filter_map(|e| match &e.body {
                AclBody::Transfer { to, seq, at_ms, .. } => Some((*e, *to, *seq, *at_ms)),
                _ => None,
            })
            .collect();
        transfers.sort_by_key(|t| (t.2, t.0.id()));
        let mut owners = vec![OwnerSpan { key: playlist.owner, from_seq: 0, until_ms: u64::MAX }];
        let mut max_seq = 0;
        for (e, to, seq, at) in transfers {
            let current = owners.last().expect("at least the creator");
            if e.signer != current.key || to == current.key || seq <= current.from_seq {
                continue;
            }
            let former = current.key;
            owners.last_mut().expect("at least the creator").until_ms = at;
            owners.push(OwnerSpan { key: to, from_seq: seq, until_ms: u64::MAX });
            max_seq = max_seq.max(seq);
            // The former owner stays an editor.
            assignments.entry(former).or_default().push(Assignment {
                role: Some(Role::Editor),
                seq,
                tiebreak: e.id(),
                cutoff: BTreeMap::new(),
            });
        }
        let owner_at = |seq: u64| {
            owners
                .iter()
                .rev()
                .find(|o| o.from_seq <= seq)
                .map(|o| o.key)
                .unwrap_or(playlist.owner)
        };
        let current_owner = owners.last().map(|o| o.key).unwrap_or(playlist.owner);
        // A capability is valid if its issuer was the owner when issuing it.
        let issuer_ok = |c: &Capability| {
            owners.iter().any(|o| {
                o.key == c.issuer && (o.key == current_owner || c.issued_at_ms < o.until_ms)
            })
        };
        // Link revocation: the most recent date, kept members gathered.
        let mut revoked_before_ms = 0;
        let mut keep: Vec<PublicKey> = Vec::new();
        for e in &sorted {
            if let AclBody::RevokeLinks { before_ms, keep: k, seq, .. } = &e.body
                && e.signer == owner_at(*seq)
            {
                revoked_before_ms = revoked_before_ms.max(*before_ms);
                keep.extend(k.iter().copied());
                max_seq = max_seq.max(*seq);
            }
        }

        // First number under which the owner named each user.
        let mut confirmed: HashMap<PublicKey, u64> = HashMap::new();
        for e in &sorted {
            if let AclBody::SetRole { user, seq, .. } = &e.body
                && e.signer == owner_at(*seq)
            {
                let first = confirmed.entry(*user).or_insert(*seq);
                *first = (*first).min(*seq);
            }
        }

        for entry in sorted {
            match &entry.body {
                AclBody::Genesis { pseudo, created_at_ms: at, .. } => {
                    created_at_ms = *at;
                    if let Some(p) = pseudo {
                        pseudos.insert(playlist.owner, p.clone());
                    }
                }
                AclBody::Join { user, pseudo, capability, .. } => {
                    if user == &playlist.owner || !issuer_ok(&capability.capability) {
                        continue;
                    }
                    if capability.capability.issued_at_ms < revoked_before_ms
                        && !keep.contains(user)
                    {
                        continue;
                    }
                    if let Some(p) = pseudo {
                        pseudos.entry(*user).or_insert_with(|| p.clone());
                    }
                    let a = Assignment {
                        role: Some(capability.capability.role),
                        seq: 0,
                        tiebreak: entry.id(),
                        cutoff: BTreeMap::new(),
                    };
                    if capability.capability.single_use {
                        let rank = (
                            confirmed.get(user).copied().unwrap_or(u64::MAX),
                            *user.as_bytes(),
                        );
                        let nonce = capability.capability.nonce.clone();
                        if single_use.get(&nonce).is_none_or(|(best, ..)| rank < *best) {
                            single_use.insert(nonce, (rank, *user, a));
                        }
                    } else {
                        assignments.entry(*user).or_default().push(a);
                    }
                }
                AclBody::SetRole { user, role, seq, cutoff, .. } => {
                    if entry.signer != owner_at(*seq) || user == &owner_at(*seq) {
                        continue;
                    }
                    max_seq = max_seq.max(*seq);
                    assignments.entry(*user).or_default().push(Assignment {
                        role: *role,
                        seq: *seq,
                        tiebreak: entry.id(),
                        cutoff: cutoff.clone(),
                    });
                }
                AclBody::Transfer { .. } | AclBody::RevokeLinks { .. } => {}
            }
        }
        for (_, user, a) in single_use.into_values() {
            assignments.entry(user).or_default().push(a);
        }
        for list in assignments.values_mut() {
            list.sort_by(|a, b| (a.seq, &a.tiebreak).cmp(&(b.seq, &b.tiebreak)));
        }
        // The current owner has no assignment: they are the owner.
        assignments.remove(&current_owner);
        Self {
            playlist,
            owners,
            assignments,
            pseudos,
            created_at_ms,
            max_seq,
            revoked_before_ms,
        }
    }

    /// Current owner (the creator, unless transferred).
    pub fn owner(&self) -> PublicKey {
        self.owners.last().map(|o| o.key).unwrap_or(self.playlist.owner)
    }

    /// Date before which issued links are no longer valid (0: no revocation).
    pub fn revoked_before_ms(&self) -> u64 {
        self.revoked_before_ms
    }

    pub fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    /// Current role of a user (latest assignment), ignoring cutoffs.
    pub fn role(
        &self,
        user: &PublicKey,
    ) -> Option<Role> {
        if user == &self.owner() {
            return Some(Role::Owner);
        }
        self.assignments.get(user)?.last()?.role
    }

    /// Role applying to operations from device `peer` starting at counter `start`.
    pub fn role_for_ops(
        &self,
        user: &PublicKey,
        peer: u64,
        start: i32,
    ) -> Option<Role> {
        if user == &self.owner()
            || (user == &self.playlist.owner && !self.assignments.contains_key(user))
        {
            return Some(Role::Owner);
        }
        let key = peer.to_string();
        self.assignments
            .get(user)?
            .iter()
            .rev()
            .find(|a| a.cutoff.get(&key).copied().unwrap_or(0) <= start)?
            .role
    }

    /// Next assignment number for the owner.
    pub fn next_seq(&self) -> u64 {
        self.assignments
            .values()
            .flat_map(|l| l.iter().map(|a| a.seq))
            .chain(std::iter::once(self.max_seq))
            .max()
            .unwrap_or(0)
            + 1
    }

    pub fn members(&self) -> Vec<Member> {
        let owner = self.owner();
        let mut out = vec![Member {
            user: owner,
            role: Role::Owner,
            pseudo: self.pseudos.get(&owner).cloned(),
        }];
        let mut others: Vec<Member> = self
            .assignments
            .keys()
            .filter_map(|u| {
                Some(Member {
                    user: *u,
                    role: self.role(u)?,
                    pseudo: self.pseudos.get(u).cloned(),
                })
            })
            .collect();
        others.sort_by(|a, b| b.role.cmp(&a.role).then(a.user.as_bytes().cmp(b.user.as_bytes())));
        out.extend(others);
        out
    }

    pub fn pseudo(
        &self,
        user: &PublicKey,
    ) -> Option<&str> {
        self.pseudos.get(user).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(
        user: &SecretKey,
        cap: &SignedCapability,
    ) -> AclEntry {
        AclEntry::sign(
            AclBody::Join {
                playlist: cap.capability.playlist,
                user: user.public(),
                pseudo: None,
                capability: cap.clone(),
                device: DeviceCert::issue(user, SecretKey::generate().public()),
                at_ms: 0,
            },
            user,
        )
    }

    #[test]
    fn playlist_id_round_trips() {
        let id = PlaylistId::new(SecretKey::generate().public());
        assert_eq!(id.to_string().parse::<PlaylistId>().unwrap(), id);
    }

    #[test]
    fn only_owner_issues_capabilities() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        cap.verify(&id).unwrap();
        // A third party can sign a capability, but the arrival it allows does not count.
        let rogue =
            SignedCapability::issue(&SecretKey::generate(), id, Role::Editor, u64::MAX, false)
                .unwrap();
        let eve = SecretKey::generate();
        assert_eq!(Acl::compute(id, [&join(&eve, &rogue)]).role(&eve.public()), None);
        let mut forged = cap.clone();
        forged.capability.role = Role::Owner;
        assert!(forged.verify(&id).is_err());
        let mut upgraded = cap;
        upgraded.capability.expires_at_ms = 1;
        assert!(upgraded.verify(&id).is_err());
    }

    #[test]
    fn join_grants_role_and_set_role_respects_cutoff() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let bob = SecretKey::generate();
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        let j = join(&bob, &cap);
        j.verify(&id).unwrap();
        let revoke = AclEntry::sign(
            AclBody::SetRole {
                playlist: id,
                user: bob.public(),
                role: None,
                seq: 1,
                cutoff: BTreeMap::from([("7".into(), 10)]),
                at_ms: 0,
            },
            &owner,
        );
        revoke.verify(&id).unwrap();
        let acl = Acl::compute(id, [&revoke, &j]);
        assert_eq!(acl.role(&bob.public()), None);
        // Before the cutoff: still an editor. After: nothing.
        assert_eq!(acl.role_for_ops(&bob.public(), 7, 4), Some(Role::Editor));
        assert_eq!(acl.role_for_ops(&bob.public(), 7, 10), None);
        // Another device of Bob's, never seen by the owner: revoked from the start.
        assert_eq!(acl.role_for_ops(&bob.public(), 8, 0), None);
        // Same result whatever the order.
        let acl2 = Acl::compute(id, [&j, &revoke]);
        assert_eq!(acl2.role_for_ops(&bob.public(), 7, 4), Some(Role::Editor));
    }

    #[test]
    fn ownership_transfer_and_link_revocation() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let ines = SecretKey::generate();
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        let j = join(&ines, &cap);
        let t = AclEntry::sign(
            AclBody::Transfer { playlist: id, to: ines.public(), seq: 1, at_ms: u64::MAX - 1 },
            &owner,
        );
        let acl = Acl::compute(id, [&j, &t]);
        assert_eq!(acl.owner(), ines.public());
        assert_eq!(
            acl.role(&owner.public()),
            Some(Role::Editor),
            "the former owner stays an editor"
        );
        // The new owner changes roles; the former one no longer can.
        let bob = SecretKey::generate();
        let jb = join(&bob, &cap);
        let by_old = AclEntry::sign(
            AclBody::SetRole {
                playlist: id,
                user: bob.public(),
                role: None,
                seq: 2,
                cutoff: BTreeMap::new(),
                at_ms: 0,
            },
            &owner,
        );
        assert_eq!(
            Acl::compute(id, [&j, &t, &jb, &by_old]).role(&bob.public()),
            Some(Role::Editor)
        );
        let by_new = AclEntry::sign(
            AclBody::SetRole {
                playlist: id,
                user: bob.public(),
                role: None,
                seq: 2,
                cutoff: BTreeMap::new(),
                at_ms: 0,
            },
            &ines,
        );
        assert_eq!(Acl::compute(id, [&j, &t, &jb, &by_new]).role(&bob.public()), None);

        // Link revocation: arrivals through an old link no longer count, except for
        // kept members.
        let carol = SecretKey::generate();
        let jc = join(&carol, &cap);
        let revoke = AclEntry::sign(
            AclBody::RevokeLinks {
                playlist: id,
                before_ms: u64::MAX,
                keep: vec![bob.public()],
                seq: 3,
                at_ms: 0,
            },
            &ines,
        );
        let acl = Acl::compute(id, [&j, &t, &jb, &jc, &revoke]);
        assert_eq!(acl.role(&bob.public()), Some(Role::Editor));
        assert_eq!(acl.role(&carol.public()), None);
    }

    #[test]
    fn competing_transfers_have_one_deterministic_winner() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        let (a, b) = (SecretKey::generate(), SecretKey::generate());
        let (ja, jb) = (join(&a, &cap), join(&b, &cap));
        let to = |k: &SecretKey| {
            AclEntry::sign(
                AclBody::Transfer { playlist: id, to: k.public(), seq: 1, at_ms: 5 },
                &owner,
            )
        };
        let (ta, tb) = (to(&a), to(&b));
        let one = Acl::compute(id, [&ja, &jb, &ta, &tb]).owner();
        let other = Acl::compute(id, [&tb, &tb, &jb, &ja, &ta]).owner();
        assert_eq!(one, other, "same result whatever the order");
        assert!(one == a.public() || one == b.public());
        // A transfer signed by a non-owner is ignored.
        let rogue = AclEntry::sign(
            AclBody::Transfer { playlist: id, to: b.public(), seq: 1, at_ms: 5 },
            &a,
        );
        assert_eq!(Acl::compute(id, [&ja, &jb, &rogue]).owner(), owner.public());
    }

    #[test]
    fn non_owner_cannot_set_roles() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let mallory = SecretKey::generate();
        let e = AclEntry::sign(
            AclBody::SetRole {
                playlist: id,
                user: mallory.public(),
                role: Some(Role::Editor),
                seq: 9,
                cutoff: BTreeMap::new(),
                at_ms: 0,
            },
            &mallory,
        );
        // Valid signature, but the log ignores it: Mallory is not the owner.
        e.verify(&id).unwrap();
        assert_eq!(Acl::compute(id, [&e]).role(&mallory.public()), None);
    }

    #[test]
    fn single_use_capability_admits_one_deterministic_winner() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, true).unwrap();
        let (a, b) = (SecretKey::generate(), SecretKey::generate());
        let (ja, jb) = (join(&a, &cap), join(&b, &cap));
        let acl = Acl::compute(id, [&ja, &jb]);
        let acl_rev = Acl::compute(id, [&jb, &ja]);
        let winner =
            if a.public().as_bytes() < b.public().as_bytes() { a.public() } else { b.public() };
        let loser = if winner == a.public() { b.public() } else { a.public() };
        for acl in [acl, acl_rev] {
            assert_eq!(acl.role(&winner), Some(Role::Editor));
            assert_eq!(acl.role(&loser), None);
        }
    }
}
