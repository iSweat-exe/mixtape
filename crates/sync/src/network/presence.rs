//! Amis, présence et bannissements, côté nœud : ce que `mixtape_share::social`
//! calcule, branché sur les connexions iroh.

use std::collections::HashMap;

use mixtape_core::TrackRef;

use crate::acl::PlaylistId;
use crate::listen::Track;
use crate::node::{Event, Frame, Node, link_of};
use crate::social::build_friends;
use crate::{AVATAR_MAX_BYTES, Friend, LinkKind, Presence, PublicKey, Result, now_ms};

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
