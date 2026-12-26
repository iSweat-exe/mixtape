//! Friends, presence and bans, node side: what `mixtape_share::social` computes, wired to
//! iroh connections.

use std::collections::HashMap;

use mixtape_core::TrackRef;

use crate::acl::PlaylistId;
use crate::listen::Track;
use crate::node::{Event, Frame, Node, link_of};
use crate::social::build_friends;
use crate::{AVATAR_MAX_BYTES, Friend, LinkKind, Presence, PublicKey, Result, now_ms};

impl Node {
    /// What I listen to and my services, announced to connected friends.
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

    /// Profile picture (small image), announced to friends with the presence; `None`
    /// removes it.
    pub fn set_avatar(
        &self,
        avatar: Option<Vec<u8>>,
    ) {
        let avatar = avatar.filter(|a| a.len() <= AVATAR_MAX_BYTES);
        self.update_presence(|p| p.avatar = avatar);
    }

    /// Name shown to friends from now on. The playlists already created or joined keep the one
    /// they were signed with.
    pub fn set_pseudo(
        &self,
        pseudo: Option<String>,
    ) {
        self.inner.set_pseudo(pseudo);
        self.update_presence(|_| {});
    }

    /// Updates my presence and sends it to connected friends if it changed.
    fn update_presence(
        &self,
        change: impl FnOnce(&mut Presence),
    ) {
        let presence = {
            let mut mine = self.inner.my_presence.lock().unwrap_or_else(|e| e.into_inner());
            let mut next = mine.clone();
            next.pseudo = self.inner.pseudo();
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

    /// Removes a member from one of my playlists and prevents re-invitation (owner only).
    /// They lose access, as with `set_role(None)`.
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

    /// Lifts the ban: the member can be invited again.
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

    /// Removes a friend: they lose access to my playlists (their additions stay) and no
    /// longer appear in the list.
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
