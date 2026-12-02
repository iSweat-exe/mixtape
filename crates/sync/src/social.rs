//! Amis : présence, playlists en commun, ajouts récents et journal local des
//! écoutes faites ensemble.
//!
//! Un « ami » est un membre d'au moins une playlist partagée avec nous. Rien
//! n'est demandé à un serveur : la présence (ce qu'il écoute, ses services)
//! passe par les connexions de synchronisation déjà ouvertes, et le reste se
//! déduit des playlists. Le journal des écoutes reste sur cet appareil.

use std::collections::{BTreeMap, HashMap};

use iroh::PublicKey;
use mixtape_core::TrackRef;
use serde::{Deserialize, Serialize};

use crate::acl::PlaylistId;
use crate::listen::Track;
use crate::node::LinkKind;

/// Présence annoncée aux pairs connectés.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    pub pseudo: Option<String>,
    /// Piste en cours d'écoute, s'il y en a une (jamais un fichier local).
    pub listening: Option<Track>,
    /// Services connectés (identifiants `spotify`, `ytmusic`…).
    pub providers: Vec<String>,
    /// Photo de profil : petite image JPEG ou PNG (voir [`AVATAR_MAX_BYTES`]).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::codec::b64_opt")]
    pub avatar: Option<Vec<u8>>,
}

/// Taille maximale d'une photo de profil reçue : au-delà, elle est ignorée.
pub const AVATAR_MAX_BYTES: usize = 64 * 1024;

/// Écoute synchronisée terminée, gardée sur cet appareil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenRecord {
    /// Titre principal entendu (ou celui de la session).
    pub title: String,
    pub users: Vec<PublicKey>,
    pub started_ms: u64,
    pub minutes: u32,
    #[serde(default)]
    pub playlist: Option<PlaylistId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocialLog {
    #[serde(default)]
    pub listens: Vec<ListenRecord>,
    /// Amis retirés : on ne les montre plus.
    #[serde(default)]
    pub removed: Vec<PublicKey>,
    /// Membres bannis d'une playlist dont on est propriétaire : exclus, et jamais
    /// réinvités (ni à la main, ni par l'offre automatique des playlists « Amis »).
    #[serde(default)]
    pub banned: Vec<(PlaylistId, PublicKey)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonPlaylist {
    pub id: PlaylistId,
    pub title: String,
    pub track_count: usize,
    pub members: Vec<(PublicKey, Option<String>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedTrack {
    pub track: TrackRef,
    pub playlist: PlaylistId,
    pub playlist_title: String,
    pub at_ms: u64,
}

/// Fiche ami.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    pub user: PublicKey,
    pub pseudo: Option<String>,
    /// Lien vers l'un de ses appareils, s'il est connecté.
    pub link: Option<LinkKind>,
    pub listening: Option<TrackRef>,
    pub providers: Vec<String>,
    /// Photo de profil annoncée (dernière reçue), si elle en a une.
    pub avatar: Option<Vec<u8>>,
    pub playlists: Vec<CommonPlaylist>,
    /// Pistes qu'il a ajoutées dans nos playlists communes, de la plus récente
    /// à la plus ancienne.
    pub added: Vec<AddedTrack>,
    /// Écoutes synchronisées faites ensemble ces 7 derniers jours.
    pub listens_this_week: u32,
}

impl Friend {
    pub fn online(&self) -> bool {
        matches!(self.link, Some(LinkKind::Direct | LinkKind::Relay))
    }
}

pub(crate) const WEEK_MS: u64 = 7 * 24 * 3600 * 1000;

/// Construit les fiches à partir des playlists et de la présence.
pub(crate) fn build_friends<'a>(
    me: &PublicKey,
    playlists: impl Iterator<Item = &'a crate::playlist::SharedPlaylist>,
    links: &HashMap<PublicKey, LinkKind>,
    presence: &HashMap<PublicKey, Presence>,
    log: &SocialLog,
    now_ms: u64,
) -> Vec<Friend> {
    let mut friends: BTreeMap<[u8; 32], Friend> = BTreeMap::new();
    for pl in playlists {
        let view = pl.view();
        let members: Vec<(PublicKey, Option<String>)> =
            view.members.iter().map(|m| (m.user, m.pseudo.clone())).collect();
        for m in &view.members {
            if &m.user == me || log.removed.contains(&m.user) {
                continue;
            }
            let f = friends.entry(*m.user.as_bytes()).or_insert_with(|| Friend {
                user: m.user,
                pseudo: None,
                link: links.get(&m.user).copied(),
                listening: None,
                providers: Vec::new(),
                avatar: None,
                playlists: Vec::new(),
                added: Vec::new(),
                listens_this_week: 0,
            });
            if f.pseudo.is_none() {
                f.pseudo = m.pseudo.clone();
            }
            f.playlists.push(CommonPlaylist {
                id: view.id,
                title: view.title.clone(),
                track_count: view.tracks.len(),
                members: members.clone(),
            });
            for t in view.tracks.iter().filter(|t| t.added_by == Some(m.user)) {
                f.added.push(AddedTrack {
                    track: t.track.clone(),
                    playlist: view.id,
                    playlist_title: view.title.clone(),
                    at_ms: t.added_at_ms,
                });
            }
        }
    }
    let mut out: Vec<Friend> = friends.into_values().collect();
    for f in &mut out {
        if let Some(p) = presence.get(&f.user) {
            if p.pseudo.is_some() {
                f.pseudo = p.pseudo.clone();
            }
            f.listening = p.listening.as_ref().map(|t| t.0.clone());
            f.providers = p.providers.clone();
            f.avatar = p.avatar.clone();
        }
        f.added.sort_by_key(|a| std::cmp::Reverse(a.at_ms));
        f.listens_this_week = log
            .listens
            .iter()
            .filter(|l| now_ms.saturating_sub(l.started_ms) < WEEK_MS && l.users.contains(&f.user))
            .count() as u32;
    }
    out.sort_by(|a, b| b.online().cmp(&a.online()).then(a.pseudo.cmp(&b.pseudo)));
    out
}

// ── Amis, côté nœud ───────────────────────────────────────────────────────

use crate::node::{Event, Frame, Node, link_of};
use crate::{Result, now_ms};

impl Node {
    /// Ce que j'écoute et mes services, annoncés aux amis connectés.
    pub fn set_presence(
        &self,
        listening: Option<TrackRef>,
        providers: Vec<String>,
    ) {
        let listening = listening.filter(|t| t.provider.is_shareable()).map(Track);
        self.update_presence(|p| {
            p.listening = listening;
            p.providers = providers;
        });
    }

    /// Photo de profil (petite image), annoncée aux amis avec la présence ;
    /// `None` la retire.
    pub fn set_avatar(
        &self,
        avatar: Option<Vec<u8>>,
    ) {
        let avatar = avatar.filter(|a| a.len() <= AVATAR_MAX_BYTES);
        self.update_presence(|p| p.avatar = avatar);
    }

    /// Modifie ma présence et l'envoie aux amis connectés si elle a changé.
    fn update_presence(
        &self,
        change: impl FnOnce(&mut Presence),
    ) {
        let presence = {
            let mut mine = self.inner.my_presence.lock().unwrap_or_else(|e| e.into_inner());
            let mut next = mine.clone();
            next.pseudo = self.inner.pseudo.clone();
            change(&mut next);
            if *mine == next {
                return;
            }
            *mine = next.clone();
            next
        };
        self.inner.send_to_all(Frame::Presence { presence });
    }

    pub fn friends(&self) -> Vec<Friend> {
        let st = self.inner.lock();
        let mut links: HashMap<PublicKey, LinkKind> = HashMap::new();
        for s in st.sessions.values() {
            let (kind, _) = link_of(&s.conn);
            let e = links.entry(s.user).or_insert(kind);
            if kind == LinkKind::Direct {
                *e = kind;
            }
        }
        build_friends(
            &self.inner.identity.user(),
            st.playlists.values().map(|e| &e.pl),
            &links,
            &st.presence,
            &st.social,
            now_ms(),
        )
    }

    /// Exclut un membre d'une de mes playlists et l'empêche d'y être réinvité
    /// (propriétaire seulement). Il perd l'accès comme avec `set_role(None)`.
    pub fn ban(
        &self,
        id: &PlaylistId,
        user: PublicKey,
    ) -> Result<()> {
        self.set_role(id, user, None)?;
        {
            let mut st = self.inner.lock();
            if !st.social.banned.contains(&(*id, user)) {
                st.social.banned.push((*id, user));
            }
            self.inner.save_social(&st.social);
        }
        self.inner.emit(Event::PlaylistsChanged);
        Ok(())
    }

    /// Lève le bannissement : le membre peut de nouveau être invité.
    pub fn unban(
        &self,
        id: &PlaylistId,
        user: PublicKey,
    ) {
        {
            let mut st = self.inner.lock();
            st.social.banned.retain(|b| *b != (*id, user));
            self.inner.save_social(&st.social);
        }
        self.inner.emit(Event::PlaylistsChanged);
    }

    /// Membres bannis de cette playlist.
    pub fn banned(
        &self,
        id: &PlaylistId,
    ) -> Vec<PublicKey> {
        self.inner
            .lock()
            .social
            .banned
            .iter()
            .filter(|(p, _)| p == id)
            .map(|(_, u)| *u)
            .collect()
    }

    /// Retire un ami : il perd l'accès à mes playlists (ses ajouts restent) et
    /// n'apparaît plus dans la liste.
    pub fn remove_friend(
        &self,
        user: PublicKey,
    ) -> Result<()> {
        let me = self.inner.identity.user();
        let owned: Vec<PlaylistId> = self
            .inner
            .lock()
            .playlists
            .iter()
            .filter(|(_, e)| e.pl.acl().owner() == me && e.pl.acl().role(&user).is_some())
            .map(|(id, _)| *id)
            .collect();
        for id in owned {
            self.set_role(&id, user, None)?;
        }
        {
            let mut st = self.inner.lock();
            if !st.social.removed.contains(&user) {
                st.social.removed.push(user);
            }
            self.inner.save_social(&st.social);
        }
        self.inner.emit(Event::FriendsChanged);
        Ok(())
    }
}
