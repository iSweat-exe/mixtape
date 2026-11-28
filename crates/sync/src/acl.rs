//! Identifiant de playlist, rôles, capacités signées et journal des membres.
//!
//! Personne n'impose les rôles sans serveur : chaque pair les vérifie. Pour que
//! tous les pairs honnêtes obtiennent le même résultat, l'état des membres est
//! une **fonction pure de l'ensemble des entrées signées connues**, sans
//! dépendre ni de l'ordre d'arrivée, ni de l'horloge locale :
//!
//! 1. Le propriétaire est fixé par l'identifiant de la playlist (sa clé
//!    d'utilisateur en fait partie) et ne peut pas changer.
//! 2. Un `Join` vaut affectation de base (numéro 0) au rôle de la capacité,
//!    s'il est signé par l'arrivant et que la capacité est signée par le
//!    propriétaire. L'expiration est vérifiée par l'appareil qui accueille
//!    l'arrivant, au moment de l'accueil ; ensuite l'entrée vaut pour tous.
//! 3. Capacité à usage unique utilisée deux fois en parallèle : seule compte
//!    l'entrée de l'arrivant dont la clé est la plus petite (octet par octet).
//! 4. Un `SetRole` du propriétaire porte un numéro croissant et une **coupure** :
//!    pour chaque appareil du membre, le dernier compteur Loro que le
//!    propriétaire avait vu. Une mise à jour d'un appareil `p` qui commence au
//!    compteur `s` est jugée sur l'affectation de plus grand numéro dont la
//!    coupure pour `p` est `<= s`. Les éditions faites avant une révocation (ou
//!    une rétrogradation) restent donc acquises chez tout le monde ; celles faites
//!    après sont refusées partout, quel que soit l'ordre d'arrivée des messages.
//! 5. À numéros égaux, l'entrée dont l'identifiant (condensé) est le plus grand l'emporte.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::str::FromStr;

use iroh::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

use crate::codec;
use crate::keys::DeviceCert;
use crate::{Error, Result};

/// Identifiant d'une playlist partagée : la clé d'utilisateur du propriétaire
/// et un aléa. Il est auto-certifiant : n'importe quel pair sait qui en est
/// propriétaire sans demander à personne.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlaylistId {
    pub owner: PublicKey,
    pub nonce: [u8; 16],
}

impl PlaylistId {
    pub fn new(owner: PublicKey) -> Self {
        Self {
            owner,
            nonce: codec::random(),
        }
    }

    /// Nom de fichier sûr.
    pub fn file_stem(&self) -> String {
        format!("{}-{}", self.owner.to_z32(), codec::hex(&self.nonce))
    }
}

impl fmt::Display for PlaylistId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.owner.to_z32(), codec::hex(&self.nonce))
    }
}

impl fmt::Debug for PlaylistId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PlaylistId({}…{})",
            self.owner.fmt_short(),
            &codec::hex(&self.nonce)[..6]
        )
    }
}

impl FromStr for PlaylistId {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let bad = || Error::BadInvite(format!("identifiant de playlist illisible : {s}"));
        let (owner, nonce) = s.split_once('.').ok_or_else(bad)?;
        let owner = PublicKey::from_z32(owner).map_err(|_| bad())?;
        let nonce = data_encoding::HEXLOWER
            .decode(nonce.as_bytes())
            .map_err(|_| bad())?;
        Ok(Self {
            owner,
            nonce: nonce.try_into().map_err(|_| bad())?,
        })
    }
}

impl Serialize for PlaylistId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for PlaylistId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Rôle d'un membre. L'ordre compte : `Reader < Editor < Owner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Voir et écouter, sans modifier.
    Reader,
    /// Ajouter, retirer, réordonner les pistes ; changer le titre.
    Editor,
    /// Tout : inviter, changer les rôles, supprimer la playlist.
    Owner,
}

impl Role {
    pub fn can_edit(self) -> bool {
        self >= Role::Editor
    }
}

/// Droit d'entrer dans une playlist, accordé par le propriétaire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    pub playlist: PlaylistId,
    pub role: Role,
    /// Fin de validité, en millisecondes Unix.
    pub expires_at_ms: u64,
    pub single_use: bool,
    /// Distingue deux capacités identiques par ailleurs (et sert de clé à
    /// l'usage unique).
    pub nonce: String,
    pub issuer: PublicKey,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCapability {
    pub capability: Capability,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

impl SignedCapability {
    pub fn issue(
        owner: &SecretKey,
        playlist: PlaylistId,
        role: Role,
        expires_at_ms: u64,
        single_use: bool,
    ) -> Result<Self> {
        if owner.public() != playlist.owner {
            return Err(Error::Forbidden("seul le propriétaire peut inviter"));
        }
        if role == Role::Owner {
            return Err(Error::Forbidden("le rôle propriétaire ne se délègue pas"));
        }
        let capability = Capability {
            playlist,
            role,
            expires_at_ms,
            single_use,
            nonce: codec::hex(&codec::random::<12>()),
            issuer: owner.public(),
        };
        let signature = owner.sign(&codec::signing_bytes("capability", &capability));
        Ok(Self {
            capability,
            signature,
        })
    }

    /// Signature et émetteur, sans l'expiration (qui dépend de l'horloge).
    pub fn verify(&self, playlist: &PlaylistId) -> Result<()> {
        let c = &self.capability;
        if &c.playlist != playlist {
            return Err(Error::BadInvite("capacité d'une autre playlist".into()));
        }
        if c.issuer != playlist.owner || c.role == Role::Owner {
            return Err(Error::BadInvite(
                "capacité non émise par le propriétaire".into(),
            ));
        }
        c.issuer
            .verify(&codec::signing_bytes("capability", c), &self.signature)
            .map_err(|_| Error::BadSignature)
    }

    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.capability.expires_at_ms
    }
}

/// Corps d'une entrée du journal des membres.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AclBody {
    /// Création de la playlist, signée par le propriétaire (porte son pseudo).
    Genesis {
        playlist: PlaylistId,
        pseudo: Option<String>,
        created_at_ms: u64,
        /// Appareil qui a créé la playlist : premier pair à joindre.
        device: DeviceCert,
    },
    /// Arrivée d'un membre grâce à une capacité, signée par l'arrivant.
    Join {
        playlist: PlaylistId,
        user: PublicKey,
        pseudo: Option<String>,
        capability: SignedCapability,
        /// Appareil de l'arrivant, pour que les autres pairs puissent le joindre.
        device: DeviceCert,
        /// Heure d'arrivée déclarée par l'arrivant (affichage seulement).
        #[serde(default)]
        at_ms: u64,
    },
    /// Changement de rôle ou révocation (`role: None`), signé par le propriétaire.
    SetRole {
        playlist: PlaylistId,
        user: PublicKey,
        role: Option<Role>,
        seq: u64,
        /// Appareil (PeerID Loro, en texte) → premier compteur soumis au nouveau rôle.
        cutoff: BTreeMap<String, i32>,
        /// Heure du changement (affichage seulement).
        #[serde(default)]
        at_ms: u64,
    },
}

impl AclBody {
    fn playlist(&self) -> &PlaylistId {
        match self {
            AclBody::Genesis { playlist, .. }
            | AclBody::Join { playlist, .. }
            | AclBody::SetRole { playlist, .. } => playlist,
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
    pub fn sign(body: AclBody, key: &SecretKey) -> Self {
        let signature = key.sign(&codec::signing_bytes("acl", &body));
        Self {
            body,
            signer: key.public(),
            signature,
        }
    }

    /// Condensé stable de l'entrée : sert à dédoublonner et à départager.
    pub fn id(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(&codec::signing_bytes("acl", &self.body));
        h.update(&self.signature.to_bytes());
        codec::hex(&h.finalize().as_bytes()[..16])
    }

    /// Appareil annoncé par l'entrée, s'il y en a un.
    pub fn device(&self) -> Option<&DeviceCert> {
        match &self.body {
            AclBody::Genesis { device, .. } | AclBody::Join { device, .. } => Some(device),
            AclBody::SetRole { .. } => None,
        }
    }

    /// Validité intrinsèque : signature, et signataire autorisé pour ce type d'entrée.
    pub fn verify(&self, playlist: &PlaylistId) -> Result<()> {
        if self.body.playlist() != playlist {
            return Err(Error::Protocol("entrée d'une autre playlist".into()));
        }
        self.signer
            .verify(&codec::signing_bytes("acl", &self.body), &self.signature)
            .map_err(|_| Error::BadSignature)?;
        if let Some(cert) = self.device() {
            cert.verify()?;
            if cert.user != self.signer {
                return Err(Error::Protocol("appareil d'un autre utilisateur".into()));
            }
        }
        match &self.body {
            AclBody::Genesis { .. } | AclBody::SetRole { .. } if self.signer != playlist.owner => {
                Err(Error::Forbidden("entrée réservée au propriétaire"))
            }
            AclBody::Join {
                user, capability, ..
            } => {
                if &self.signer != user {
                    return Err(Error::BadSignature);
                }
                capability.verify(playlist)
            }
            _ => Ok(()),
        }
    }
}

/// Une affectation de rôle, après résolution des règles ci-dessus.
#[derive(Debug, Clone)]
struct Assignment {
    role: Option<Role>,
    seq: u64,
    tiebreak: String,
    cutoff: BTreeMap<String, i32>,
}

/// Un membre, tel que l'interface le montre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub user: PublicKey,
    pub role: Role,
    pub pseudo: Option<String>,
}

/// État des membres, calculé à partir d'un ensemble d'entrées.
#[derive(Debug, Clone)]
pub struct Acl {
    playlist: PlaylistId,
    assignments: HashMap<PublicKey, Vec<Assignment>>,
    pseudos: HashMap<PublicKey, String>,
    created_at_ms: u64,
}

impl Acl {
    /// `entries` doit ne contenir que des entrées déjà vérifiées.
    pub fn compute<'a>(
        playlist: PlaylistId,
        entries: impl IntoIterator<Item = &'a AclEntry>,
    ) -> Self {
        let mut assignments: HashMap<PublicKey, Vec<Assignment>> = HashMap::new();
        let mut pseudos = HashMap::new();
        let mut created_at_ms = 0;
        // Usage unique : nonce → (clé gagnante, affectation).
        let mut single_use: HashMap<String, (PublicKey, Assignment)> = HashMap::new();

        let mut sorted: Vec<&AclEntry> = entries.into_iter().collect();
        sorted.sort_by_key(|e| e.id());
        sorted.dedup_by_key(|e| e.id());

        for entry in sorted {
            match &entry.body {
                AclBody::Genesis {
                    pseudo,
                    created_at_ms: at,
                    ..
                } => {
                    created_at_ms = *at;
                    if let Some(p) = pseudo {
                        pseudos.insert(playlist.owner, p.clone());
                    }
                }
                AclBody::Join {
                    user,
                    pseudo,
                    capability,
                    ..
                } => {
                    if user == &playlist.owner {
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
                        let slot = single_use.entry(capability.capability.nonce.clone());
                        match slot {
                            std::collections::hash_map::Entry::Vacant(v) => {
                                v.insert((*user, a));
                            }
                            std::collections::hash_map::Entry::Occupied(mut o) => {
                                if user.as_bytes() < o.get().0.as_bytes() {
                                    o.insert((*user, a));
                                }
                            }
                        }
                    } else {
                        assignments.entry(*user).or_default().push(a);
                    }
                }
                AclBody::SetRole {
                    user,
                    role,
                    seq,
                    cutoff,
                    ..
                } => {
                    if user == &playlist.owner {
                        continue;
                    }
                    assignments.entry(*user).or_default().push(Assignment {
                        role: *role,
                        seq: *seq,
                        tiebreak: entry.id(),
                        cutoff: cutoff.clone(),
                    });
                }
            }
        }
        for (_, (user, a)) in single_use {
            assignments.entry(user).or_default().push(a);
        }
        for list in assignments.values_mut() {
            list.sort_by(|a, b| (a.seq, &a.tiebreak).cmp(&(b.seq, &b.tiebreak)));
        }
        Self {
            playlist,
            assignments,
            pseudos,
            created_at_ms,
        }
    }

    pub fn playlist(&self) -> &PlaylistId {
        &self.playlist
    }

    pub fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    /// Rôle courant d'un utilisateur (dernière affectation), sans tenir compte des coupures.
    pub fn role(&self, user: &PublicKey) -> Option<Role> {
        if user == &self.playlist.owner {
            return Some(Role::Owner);
        }
        self.assignments.get(user)?.last()?.role
    }

    /// Rôle qui s'applique à des opérations de l'appareil `peer` commençant au compteur `start`.
    pub fn role_for_ops(&self, user: &PublicKey, peer: u64, start: i32) -> Option<Role> {
        if user == &self.playlist.owner {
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

    /// Prochain numéro d'affectation pour le propriétaire.
    pub fn next_seq(&self) -> u64 {
        self.assignments
            .values()
            .flat_map(|l| l.iter().map(|a| a.seq))
            .max()
            .unwrap_or(0)
            + 1
    }

    pub fn members(&self) -> Vec<Member> {
        let mut out = vec![Member {
            user: self.playlist.owner,
            role: Role::Owner,
            pseudo: self.pseudos.get(&self.playlist.owner).cloned(),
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
        others.sort_by(|a, b| {
            b.role
                .cmp(&a.role)
                .then(a.user.as_bytes().cmp(b.user.as_bytes()))
        });
        out.extend(others);
        out
    }

    pub fn pseudo(&self, user: &PublicKey) -> Option<&str> {
        self.pseudos.get(user).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(user: &SecretKey, cap: &SignedCapability) -> AclEntry {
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
        assert!(
            SignedCapability::issue(&SecretKey::generate(), id, Role::Editor, 0, false).is_err()
        );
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
        // Avant la coupure : encore éditeur. Après : plus rien.
        assert_eq!(acl.role_for_ops(&bob.public(), 7, 4), Some(Role::Editor));
        assert_eq!(acl.role_for_ops(&bob.public(), 7, 10), None);
        // Un autre appareil de Bob, jamais vu par le propriétaire : révoqué dès le début.
        assert_eq!(acl.role_for_ops(&bob.public(), 8, 0), None);
        // Même résultat quel que soit l'ordre.
        let acl2 = Acl::compute(id, [&j, &revoke]);
        assert_eq!(acl2.role_for_ops(&bob.public(), 7, 4), Some(Role::Editor));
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
        assert!(e.verify(&id).is_err());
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
        let winner = if a.public().as_bytes() < b.public().as_bytes() {
            a.public()
        } else {
            b.public()
        };
        let loser = if winner == a.public() {
            b.public()
        } else {
            a.public()
        };
        for acl in [acl, acl_rev] {
            assert_eq!(acl.role(&winner), Some(Role::Editor));
            assert_eq!(acl.role(&loser), None);
        }
    }
}
