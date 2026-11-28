//! Le document partagé d'une playlist.
//!
//! L'état visible est une **fonction pure de deux ensembles** : les entrées du
//! journal des membres et les mises à jour signées connues. Le document Loro
//! est reconstruit à partir des seules mises à jour acceptées par le journal ;
//! les autres restent en quarantaine (elles peuvent devenir acceptables quand
//! arrive l'entrée qui les autorise, par exemple le `Join` de leur auteur).
//! Deux pairs qui connaissent les mêmes messages ont donc exactement le même
//! document, quel que soit l'ordre dans lequel ils les ont reçus.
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
//! Les membres ne sont pas dans le document Loro : ils viennent du journal
//! signé ([`crate::acl`]), qu'aucun éditeur ne peut modifier.

use std::collections::{BTreeMap, HashMap};

use iroh::PublicKey;
use loro::{ExportMode, IdSpan, LoroDoc, LoroMap, LoroValue, ValueOrContainer};
use mixtape_core::{ProviderId, TrackRef};

use crate::acl::{Acl, AclBody, AclEntry, Member, PlaylistId, Role, SignedCapability};
use crate::keys::Identity;
use crate::update::{SignedUpdate, peer_id_of};
use crate::{Error, Result, now_ms};

pub(crate) const TRACKS: &str = "tracks";
pub(crate) const TITLE: &str = "title";
pub(crate) const DESCRIPTION: &str = "description";
const META: &str = "meta";

/// Une piste de la playlist, avec qui l'a ajoutée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEntry {
    pub track: TrackRef,
    pub added_by: Option<PublicKey>,
    pub added_by_pseudo: Option<String>,
    pub added_at_ms: u64,
    /// Référence d'origine (`spotify:ID`) d'une piste importée.
    pub origin: Option<String>,
}

/// Pourquoi une mise à jour signée n'est pas appliquée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// Son auteur n'est pas (encore) membre : elle attend peut-être son `Join`.
    NotMember,
    /// Son auteur est lecteur.
    ReadOnly,
    /// Son auteur a été révoqué ou rétrogradé avant ces opérations.
    Revoked,
    /// Elle dépend d'opérations absentes ou refusées.
    MissingDependencies,
}

/// Une mise à jour refusée ou en attente, pour l'écran Conflits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub author: PublicKey,
    pub author_pseudo: Option<String>,
    pub device: PublicKey,
    pub operations: u32,
    pub reason: RejectReason,
}

/// Instantané lisible d'une playlist, sans aucun type Loro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistView {
    pub id: PlaylistId,
    pub title: String,
    pub description: String,
    pub created_at_ms: u64,
    /// D'où vient la playlist (`spotify-import`, …), si elle a été importée.
    pub origin: Option<String>,
    pub tracks: Vec<TrackEntry>,
    pub members: Vec<Member>,
    pub my_role: Option<Role>,
    pub devices: Vec<(PublicKey, PublicKey)>,
    pub rejections: Vec<Rejection>,
}

#[derive(Debug)]
pub struct SharedPlaylist {
    id: PlaylistId,
    me: Identity,
    acl_entries: BTreeMap<String, AclEntry>,
    /// Toutes les mises à jour à la signature valide, acceptées ou non.
    updates: BTreeMap<(u64, i32), SignedUpdate>,
    acl: Acl,
    doc: LoroDoc,
}

impl SharedPlaylist {
    /// Crée une playlist dont `me` est propriétaire.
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

    /// Reconstruit une playlist à partir de messages déjà reçus (disque, réseau).
    /// Les messages invalides sont ignorés.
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

    /// Recalcule le journal puis le document à partir de zéro.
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

    /// Raison de refus selon le journal seul (sans les dépendances).
    fn reject_reason(&self, u: &SignedUpdate) -> Option<RejectReason> {
        match self.acl.role_for_ops(u.author(), u.peer, u.start) {
            Some(r) if r.can_edit() => None,
            Some(_) => Some(RejectReason::ReadOnly),
            None if self.acl_entries.values().any(|e| match &e.body {
                AclBody::Join { user, .. } | AclBody::SetRole { user, .. } => user == u.author(),
                AclBody::Genesis { .. } => false,
            }) =>
            {
                Some(RejectReason::Revoked)
            }
            None => Some(RejectReason::NotMember),
        }
    }

    /// Ajoute des entrées du journal. Renvoie celles qui étaient nouvelles.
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

    /// Ajoute des mises à jour signées. Renvoie celles qui étaient nouvelles et
    /// valides (à relayer), qu'elles soient appliquées ou mises en quarantaine.
    pub fn ingest_updates(
        &mut self,
        updates: impl IntoIterator<Item = SignedUpdate>,
    ) -> Result<Vec<SignedUpdate>> {
        let mut fresh = Vec::new();
        let mut to_import = Vec::new();
        for u in updates {
            let key = (u.peer, u.start);
            if self.updates.contains_key(&key) {
                continue;
            }
            if u.verify(&self.id).is_err() {
                continue;
            }
            // Un pair honnête ne relit jamais son propre PeerID depuis le réseau
            // avec un contenu différent : on ignore ce qui prétend venir de nous.
            if u.peer == self.my_peer() {
                continue;
            }
            if self.reject_reason(&u).is_none() {
                to_import.push(u.payload.clone());
            }
            self.updates.insert(key, u.clone());
            fresh.push(u);
        }
        if !to_import.is_empty() {
            self.doc.import_batch(&to_import)?;
        }
        Ok(fresh)
    }

    /// Applique une modification locale et renvoie la mise à jour signée à diffuser.
    fn edit(&mut self, f: impl FnOnce(&LoroDoc) -> Result<()>) -> Result<SignedUpdate> {
        let peer = self.my_peer();
        let start = self.doc.oplog_vv().get(&peer).copied().unwrap_or(0);
        let stored_end = self
            .updates
            .range((peer, i32::MIN)..=(peer, i32::MAX))
            .map(|(_, u)| u.end)
            .max()
            .unwrap_or(0);
        if stored_end != start {
            // Certaines de nos propres opérations ne sont pas appliquées
            // (révocation passée) : écrire réutiliserait leurs compteurs.
            return Err(Error::Forbidden("historique local incomplet"));
        }
        match self.acl.role_for_ops(&self.me.user(), peer, start) {
            Some(r) if r.can_edit() => {}
            _ => return Err(Error::Forbidden("rôle lecteur")),
        }
        f(&self.doc)?;
        self.doc.commit();
        let end = self.doc.oplog_vv().get(&peer).copied().unwrap_or(0);
        if end == start {
            return Err(Error::Loro("aucune opération produite".into()));
        }
        let payload = self
            .doc
            .export(ExportMode::updates_in_range(vec![IdSpan::new(
                peer, start, end,
            )]))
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

    pub fn set_title(&mut self, title: &str) -> Result<SignedUpdate> {
        let title = title.to_owned();
        self.edit(move |doc| {
            doc.get_text(TITLE)
                .update(&title, Default::default())
                .map_err(|e| Error::Loro(e.to_string()))
        })
    }

    pub fn set_description(&mut self, text: &str) -> Result<SignedUpdate> {
        let text = text.to_owned();
        self.edit(move |doc| {
            doc.get_text(DESCRIPTION)
                .update(&text, Default::default())
                .map_err(|e| Error::Loro(e.to_string()))
        })
    }

    /// Note l'origine de la playlist (import), dans ses métadonnées.
    pub fn set_origin(&mut self, origin: &str) -> Result<SignedUpdate> {
        let origin = origin.to_owned();
        self.edit(move |doc| {
            doc.get_map(META).insert("origin", origin.as_str())?;
            Ok(())
        })
    }

    /// Ajoute plusieurs pistes à la fin, en une seule mise à jour signée.
    /// Chaque piste peut garder sa référence d'origine (`spotify:ID`).
    pub fn push_tracks(&mut self, tracks: &[(TrackRef, Option<String>)]) -> Result<SignedUpdate> {
        if tracks.iter().any(|(t, _)| !t.provider.is_shareable()) {
            return Err(Error::Forbidden("un fichier local ne se partage pas"));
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

    pub fn push_track(&mut self, track: &TrackRef) -> Result<SignedUpdate> {
        let len = self.doc.get_movable_list(TRACKS).len();
        self.insert_track(len, track)
    }

    pub fn insert_track(&mut self, pos: usize, track: &TrackRef) -> Result<SignedUpdate> {
        if !track.provider.is_shareable() {
            return Err(Error::Forbidden("un fichier local ne se partage pas"));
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

    pub fn remove_track(&mut self, pos: usize) -> Result<SignedUpdate> {
        self.edit(move |doc| {
            let list = doc.get_movable_list(TRACKS);
            if pos >= list.len() {
                return Err(Error::OutOfRange);
            }
            list.delete(pos, 1)?;
            Ok(())
        })
    }

    pub fn move_track(&mut self, from: usize, to: usize) -> Result<SignedUpdate> {
        self.edit(move |doc| {
            let list = doc.get_movable_list(TRACKS);
            if from >= list.len() || to >= list.len() {
                return Err(Error::OutOfRange);
            }
            list.mov(from, to)?;
            Ok(())
        })
    }

    /// Émet une capacité d'invitation (propriétaire seulement).
    pub fn invite(&self, role: Role, ttl_ms: u64, single_use: bool) -> Result<SignedCapability> {
        SignedCapability::issue(
            self.me.user_secret(),
            self.id,
            role,
            now_ms().saturating_add(ttl_ms),
            single_use,
        )
    }

    /// Entrée `Join` que l'arrivant signe avec la capacité reçue.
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

    /// Change le rôle d'un membre, ou le révoque (`None`). La coupure fige ce
    /// que ce propriétaire a déjà vu de ses appareils : ces éditions restent.
    pub fn set_role(&mut self, user: PublicKey, role: Option<Role>) -> Result<AclEntry> {
        if self.me.user() != self.id.owner {
            return Err(Error::Forbidden("seul le propriétaire change les rôles"));
        }
        if role == Some(Role::Owner) {
            return Err(Error::Forbidden("le rôle propriétaire ne se délègue pas"));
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

    /// Vecteur de version des messages signés détenus : PeerID → fin du dernier intervalle.
    pub fn version_vector(&self) -> BTreeMap<u64, i32> {
        let mut vv = BTreeMap::new();
        for u in self.updates.values() {
            let e = vv.entry(u.peer).or_insert(0);
            *e = (*e).max(u.end);
        }
        vv
    }

    /// Mises à jour qu'un pair au vecteur `theirs` n'a pas encore.
    pub fn missing_for(&self, theirs: &BTreeMap<u64, i32>) -> Vec<SignedUpdate> {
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

    /// Mises à jour appliquées au document (selon le journal des membres).
    pub(crate) fn accepted_updates(&self) -> impl Iterator<Item = &SignedUpdate> {
        self.updates
            .values()
            .filter(|u| self.reject_reason(u).is_none())
    }

    pub(crate) fn doc(&self) -> &LoroDoc {
        &self.doc
    }

    /// Défait une modification du fil d'activité, par une nouvelle édition.
    pub fn undo(&mut self, undo: &crate::activity::Undo) -> Result<SignedUpdate> {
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
                    return Err(Error::Forbidden("un fichier local ne se partage pas"));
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

    /// Appareils connus : (appareil, utilisateur). Ce sont les pairs à joindre.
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

    /// Valeur complète du document : deux pairs convergés ont la même.
    /// Lire un conteneur racine le fait apparaître (vide) dans la valeur ; on
    /// les touche donc tous avant, pour comparer le contenu et non l'historique
    /// des lectures.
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

    fn track_from_value(&self, v: &LoroValue) -> Option<TrackEntry> {
        let LoroValue::Map(map) = v else { return None };
        let s = |k: &str| match map.get(k) {
            Some(LoroValue::String(s)) => Some(s.to_string()),
            _ => None,
        };
        let n = |k: &str| match map.get(k) {
            Some(LoroValue::I64(n)) => Some(*n),
            _ => None,
        };
        let provider: ProviderId = s("provider")?.parse().ok()?;
        let mut track = TrackRef::new(provider, s("id")?);
        track.isrc = s("isrc");
        track.title = s("title");
        track.artist = s("artist");
        track.duration_ms = n("duration_ms").map(|d| d as u32);
        let added_by = s("added_by").and_then(|z| PublicKey::from_z32(&z).ok());
        Some(TrackEntry {
            added_by_pseudo: added_by.and_then(|k| self.acl.pseudo(&k).map(str::to_owned)),
            added_by,
            added_at_ms: n("added_at").unwrap_or(0) as u64,
            origin: s("origin"),
            track,
        })
    }

    /// Mises à jour refusées ou en attente.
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
            devices: self.devices(),
            rejections: self.rejections(),
        }
    }

    /// Pseudo d'un utilisateur selon le journal.
    pub fn pseudo_of(&self, user: &PublicKey) -> Option<String> {
        self.acl.pseudo(user).map(str::to_owned)
    }

    /// Nombre d'opérations par auteur (diagnostic).
    pub fn ops_by_author(&self) -> HashMap<PublicKey, u32> {
        let mut out = HashMap::new();
        for u in self.updates.values() {
            *out.entry(*u.author()).or_default() += (u.end - u.start) as u32;
        }
        out
    }
}

fn write_track(map: &LoroMap, track: &TrackRef, me: &str) -> Result<()> {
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
    map.insert("added_by", me)?;
    map.insert("added_at", now_ms() as i64)?;
    Ok(())
}
