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
//! 6. La propriété se transfère par une entrée `Transfer` signée par le
//!    propriétaire du moment (chaîne ordonnée par numéro). L'ancien propriétaire
//!    reste éditeur ; les liens qu'il avait émis avant le transfert restent valables.
//! 7. `RevokeLinks` du propriétaire invalide les liens émis avant une date :
//!    une arrivée par un tel lien ne compte plus, sauf pour les membres déjà là
//!    (liste `keep`).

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
    /// Date d'émission (révocation des liens émis avant une date).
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
    /// Émet une capacité. C'est le journal des membres qui décide si l'émetteur
    /// était bien propriétaire (voir [`Acl::compute`]).
    pub fn issue(
        owner: &SecretKey,
        playlist: PlaylistId,
        role: Role,
        expires_at_ms: u64,
        single_use: bool,
    ) -> Result<Self> {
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
            issued_at_ms: crate::now_ms(),
        };
        let signature = owner.sign(&codec::signing_bytes("capability", &capability));
        Ok(Self {
            capability,
            signature,
        })
    }

    /// Signature, sans l'expiration (qui dépend de l'horloge) ni le droit de
    /// l'émetteur (qui dépend du journal : voir [`Acl::compute`]).
    pub fn verify(&self, playlist: &PlaylistId) -> Result<()> {
        let c = &self.capability;
        if &c.playlist != playlist {
            return Err(Error::BadInvite("capacité d'une autre playlist".into()));
        }
        if c.role == Role::Owner {
            return Err(Error::BadInvite(
                "le rôle propriétaire ne se délègue pas".into(),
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
    /// Transfert de la propriété, signé par le propriétaire du moment.
    Transfer {
        playlist: PlaylistId,
        to: PublicKey,
        seq: u64,
        at_ms: u64,
    },
    /// Révocation des liens émis avant `before_ms` ; les membres de `keep` restent.
    RevokeLinks {
        playlist: PlaylistId,
        before_ms: u64,
        keep: Vec<PublicKey>,
        seq: u64,
        at_ms: u64,
    },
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
            _ => None,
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
            // Le créateur est fixé par l'identifiant ; les autres entrées du
            // propriétaire sont jugées par `Acl::compute` (chaîne des transferts).
            AclBody::Genesis { .. } if self.signer != playlist.owner => {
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
/// Un propriétaire de la chaîne : à partir de quel numéro, et jusqu'à quand
/// (heure du transfert suivant) ses liens restent émis à bon droit.
#[derive(Debug, Clone)]
struct OwnerSpan {
    key: PublicKey,
    from_seq: u64,
    until_ms: u64,
}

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

        // Chaîne des propriétaires : transferts par numéro croissant, chacun
        // valable s'il est signé par le propriétaire du moment.
        let mut transfers: Vec<(&AclEntry, PublicKey, u64, u64)> = sorted
            .iter()
            .filter_map(|e| match &e.body {
                AclBody::Transfer { to, seq, at_ms, .. } => Some((*e, *to, *seq, *at_ms)),
                _ => None,
            })
            .collect();
        transfers.sort_by_key(|t| (t.2, t.0.id()));
        let mut owners = vec![OwnerSpan {
            key: playlist.owner,
            from_seq: 0,
            until_ms: u64::MAX,
        }];
        let mut max_seq = 0;
        for (e, to, seq, at) in transfers {
            let current = owners.last().expect("au moins le créateur");
            if e.signer != current.key || to == current.key || seq <= current.from_seq {
                continue;
            }
            let former = current.key;
            owners.last_mut().expect("au moins le créateur").until_ms = at;
            owners.push(OwnerSpan {
                key: to,
                from_seq: seq,
                until_ms: u64::MAX,
            });
            max_seq = max_seq.max(seq);
            // L'ancien propriétaire reste éditeur.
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
        // Une capacité vaut si son émetteur était propriétaire quand il l'a émise.
        let issuer_ok = |c: &Capability| {
            owners.iter().any(|o| {
                o.key == c.issuer && (o.key == current_owner || c.issued_at_ms < o.until_ms)
            })
        };
        // Révocation des liens : la plus récente date, membres gardés réunis.
        let mut revoked_before_ms = 0;
        let mut keep: Vec<PublicKey> = Vec::new();
        for e in &sorted {
            if let AclBody::RevokeLinks {
                before_ms,
                keep: k,
                seq,
                ..
            } = &e.body
                && e.signer == owner_at(*seq)
            {
                revoked_before_ms = revoked_before_ms.max(*before_ms);
                keep.extend(k.iter().copied());
                max_seq = max_seq.max(*seq);
            }
        }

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
        for (_, (user, a)) in single_use {
            assignments.entry(user).or_default().push(a);
        }
        for list in assignments.values_mut() {
            list.sort_by(|a, b| (a.seq, &a.tiebreak).cmp(&(b.seq, &b.tiebreak)));
        }
        // Le propriétaire du moment n'a pas d'affectation : il est propriétaire.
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

    /// Propriétaire actuel (le créateur, sauf transfert).
    pub fn owner(&self) -> PublicKey {
        self.owners
            .last()
            .map(|o| o.key)
            .unwrap_or(self.playlist.owner)
    }

    /// Date avant laquelle les liens émis ne valent plus (0 : aucune révocation).
    pub fn revoked_before_ms(&self) -> u64 {
        self.revoked_before_ms
    }

    pub fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    /// Rôle courant d'un utilisateur (dernière affectation), sans tenir compte des coupures.
    pub fn role(&self, user: &PublicKey) -> Option<Role> {
        if user == &self.owner() {
            return Some(Role::Owner);
        }
        self.assignments.get(user)?.last()?.role
    }

    /// Rôle qui s'applique à des opérations de l'appareil `peer` commençant au compteur `start`.
    pub fn role_for_ops(&self, user: &PublicKey, peer: u64, start: i32) -> Option<Role> {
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

    /// Prochain numéro d'affectation pour le propriétaire.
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
        // Un tiers peut signer une capacité, mais l'arrivée qu'elle permet ne compte pas.
        let rogue =
            SignedCapability::issue(&SecretKey::generate(), id, Role::Editor, u64::MAX, false)
                .unwrap();
        let eve = SecretKey::generate();
        assert_eq!(
            Acl::compute(id, [&join(&eve, &rogue)]).role(&eve.public()),
            None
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
    fn ownership_transfer_and_link_revocation() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let ines = SecretKey::generate();
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        let j = join(&ines, &cap);
        let t = AclEntry::sign(
            AclBody::Transfer {
                playlist: id,
                to: ines.public(),
                seq: 1,
                at_ms: u64::MAX - 1,
            },
            &owner,
        );
        let acl = Acl::compute(id, [&j, &t]);
        assert_eq!(acl.owner(), ines.public());
        assert_eq!(
            acl.role(&owner.public()),
            Some(Role::Editor),
            "l'ancien propriétaire reste éditeur"
        );
        // Le nouveau propriétaire change les rôles ; l'ancien ne le peut plus.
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
        assert_eq!(
            Acl::compute(id, [&j, &t, &jb, &by_new]).role(&bob.public()),
            None
        );

        // Révocation des liens : les arrivées par un vieux lien ne comptent plus,
        // sauf pour les membres gardés.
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
                AclBody::Transfer {
                    playlist: id,
                    to: k.public(),
                    seq: 1,
                    at_ms: 5,
                },
                &owner,
            )
        };
        let (ta, tb) = (to(&a), to(&b));
        let one = Acl::compute(id, [&ja, &jb, &ta, &tb]).owner();
        let other = Acl::compute(id, [&tb, &tb, &jb, &ja, &ta]).owner();
        assert_eq!(one, other, "même résultat quel que soit l'ordre");
        assert!(one == a.public() || one == b.public());
        // Un transfert signé par un non-propriétaire est ignoré.
        let rogue = AclEntry::sign(
            AclBody::Transfer {
                playlist: id,
                to: b.public(),
                seq: 1,
                at_ms: 5,
            },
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
        // Signature valable, mais le journal l'ignore : Mallory n'est pas propriétaire.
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
