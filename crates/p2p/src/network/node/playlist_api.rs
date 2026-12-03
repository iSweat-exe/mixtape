//! Playlist editing API of the node: create, edit tracks, roles, links, versions, offers.

use super::*;

impl Node {
    pub fn playlists(&self) -> Vec<PlaylistView> {
        let st = self.inner.lock();
        let mut out: Vec<PlaylistView> = st.playlists.values().map(|e| e.pl.view()).collect();
        out.sort_by(|a, b| a.created_at_ms.cmp(&b.created_at_ms).then(a.title.cmp(&b.title)));
        out
    }

    pub fn playlist(
        &self,
        id: &PlaylistId,
    ) -> Option<PlaylistView> {
        self.inner.lock().playlists.get(id).map(|e| e.pl.view())
    }

    /// Raw value of the document (convergence tests).
    pub fn deep_value(
        &self,
        id: &PlaylistId,
    ) -> Option<loro::LoroValue> {
        self.inner.lock().playlists.get(id).map(|e| e.pl.deep_value())
    }

    pub fn create_playlist(
        &self,
        title: &str,
    ) -> Result<PlaylistId> {
        let (pl, _, _) =
            SharedPlaylist::create(self.inner.identity.clone(), title, self.inner.pseudo.clone())?;
        let id = *pl.id();
        let entry = Entry { pl, hints: Vec::new() };
        self.inner.save(&entry);
        self.inner.lock().playlists.insert(id, entry);
        self.inner.emit(Event::PlaylistsChanged);
        Ok(id)
    }

    /// Leaves a playlist: removes the local copy and closes the connections.
    pub fn leave(
        &self,
        id: &PlaylistId,
    ) -> Result<()> {
        let mut st = self.inner.lock();
        st.playlists.remove(id);
        st.issued.retain(|(p, _, _)| p != id);
        st.offered.retain(|(p, _)| p != id);
        st.attempts.retain(|(p, _), _| p != id);
        st.unsent.remove(id);
        st.unsent_since.remove(id);
        let keys: Vec<_> = st.sessions.keys().filter(|(p, _)| p == id).copied().collect();
        for k in keys {
            if let Some(s) = st.sessions.remove(&k) {
                s.conn.close(0u32.into(), b"leave");
            }
        }
        drop(st);
        if let Some(store) = &self.inner.store {
            store.remove(id)?;
        }
        self.inner.emit(Event::PlaylistsChanged);
        Ok(())
    }

    pub(crate) fn edit(
        &self,
        id: &PlaylistId,
        f: impl FnOnce(&mut SharedPlaylist) -> Result<SignedUpdate>,
    ) -> Result<()> {
        let update = {
            let mut st = self.inner.lock();
            let entry = st.playlists.get_mut(id).ok_or(Error::UnknownPlaylist)?;
            let u = f(&mut entry.pl)?;
            self.inner.save(entry);
            if !st.sessions.keys().any(|(p, _)| p == id) {
                *st.unsent.entry(*id).or_default() += 1;
                st.unsent_since.entry(*id).or_insert_with(now_ms);
            }
            u
        };
        self.inner.broadcast(id, None, Frame::Updates { updates: vec![update] });
        self.inner.emit(Event::PlaylistChanged(*id));
        Ok(())
    }

    /// Playlist created by an import: origin noted, tracks added in one block.
    pub fn create_imported(
        &self,
        title: &str,
        origin: &str,
        tracks: &[(TrackRef, Option<String>)],
    ) -> Result<PlaylistId> {
        let id = self.create_playlist(title)?;
        self.edit(&id, |pl| pl.set_origin(origin))?;
        if !tracks.is_empty() {
            self.edit(&id, |pl| pl.push_tracks(tracks))?;
        }
        Ok(id)
    }

    pub fn push_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[(TrackRef, Option<String>)],
    ) -> Result<()> {
        self.edit(id, |pl| {
            let refs: Vec<TrackRef> = tracks.iter().map(|(t, _)| t.clone()).collect();
            pl.check_add(&refs)?;
            pl.push_tracks(tracks)
        })
    }

    /// Time of the first edit of this playlist not yet sent.
    pub fn unsent_since(
        &self,
        id: &PlaylistId,
    ) -> Option<u64> {
        self.inner.lock().unsent_since.get(id).copied()
    }

    pub fn push_track(
        &self,
        id: &PlaylistId,
        track: &TrackRef,
    ) -> Result<()> {
        self.edit(id, |pl| {
            pl.check_add(std::slice::from_ref(track))?;
            pl.push_track(track)
        })
    }

    pub fn insert_track(
        &self,
        id: &PlaylistId,
        pos: usize,
        track: &TrackRef,
    ) -> Result<()> {
        self.edit(id, |pl| {
            pl.check_add(std::slice::from_ref(track))?;
            pl.insert_track(pos, track)
        })
    }

    pub fn remove_track(
        &self,
        id: &PlaylistId,
        pos: usize,
    ) -> Result<()> {
        self.edit(id, |pl| pl.remove_track(pos))
    }

    pub fn move_track(
        &self,
        id: &PlaylistId,
        from: usize,
        to: usize,
    ) -> Result<()> {
        self.edit(id, |pl| pl.move_track(from, to))
    }

    pub fn set_title(
        &self,
        id: &PlaylistId,
        title: &str,
    ) -> Result<()> {
        self.edit(id, |pl| pl.set_title(title))
    }

    pub fn set_description(
        &self,
        id: &PlaylistId,
        text: &str,
    ) -> Result<()> {
        self.edit(id, |pl| pl.set_description(text))
    }

    /// Changes a member's role or revokes it (owner only).
    pub fn set_role(
        &self,
        id: &PlaylistId,
        user: PublicKey,
        role: Option<Role>,
    ) -> Result<()> {
        let entry = self.commit_acl(id, |pl| pl.set_role(user, role))?;
        if role.is_none() {
            // Nothing more to exchange with its devices.
            let mut st = self.inner.lock();
            let gone: Vec<_> = st
                .sessions
                .iter()
                .filter(|((p, _), s)| p == id && s.user == user)
                .map(|(k, _)| *k)
                .collect();
            for k in gone {
                if let Some(s) = st.sessions.remove(&k) {
                    s.conn.close(0u32.into(), b"revoked");
                }
            }
        }
        self.publish_acl(id, entry);
        Ok(())
    }

    /// Members' journal entry produced here: applied and recorded.
    pub(super) fn commit_acl(
        &self,
        id: &PlaylistId,
        f: impl FnOnce(&mut SharedPlaylist) -> Result<AclEntry>,
    ) -> Result<AclEntry> {
        let mut st = self.inner.lock();
        let e = st.playlists.get_mut(id).ok_or(Error::UnknownPlaylist)?;
        let entry = f(&mut e.pl)?;
        self.inner.save(e);
        Ok(entry)
    }

    /// Broadcasts a journal entry to connected peers and notifies the UI.
    pub(super) fn publish_acl(
        &self,
        id: &PlaylistId,
        entry: AclEntry,
    ) {
        self.inner.broadcast(id, None, Frame::Acl { entries: vec![entry] });
        self.inner.emit(Event::PlaylistChanged(*id));
    }

    pub fn journal(&self) -> Vec<JournalEntry> {
        self.inner.lock().journal.iter().rev().cloned().collect()
    }

    /// Invitation links still valid (issued here, neither expired nor revoked).
    pub fn active_links(
        &self,
        id: &PlaylistId,
    ) -> usize {
        let st = self.inner.lock();
        let revoked = st.playlists.get(id).map(|e| e.pl.acl().revoked_before_ms()).unwrap_or(0);
        let now = now_ms();
        st.issued
            .iter()
            .filter(|(p, at, exp)| p == id && *exp > now && *at >= revoked)
            .count()
    }

    /// Revokes the active links; members already in stay.
    pub fn revoke_links(
        &self,
        id: &PlaylistId,
    ) -> Result<()> {
        let entry = self.commit_acl(id, |pl| pl.revoke_links())?;
        self.publish_acl(id, entry);
        Ok(())
    }

    /// Transfers ownership to a member; we stay an editor.
    pub fn transfer(
        &self,
        id: &PlaylistId,
        to: PublicKey,
    ) -> Result<()> {
        let entry = self.commit_acl(id, |pl| pl.transfer(to))?;
        self.publish_acl(id, entry);
        Ok(())
    }

    pub fn set_settings(
        &self,
        id: &PlaylistId,
        settings: &crate::playlist::PlaylistSettings,
    ) -> Result<()> {
        self.edit(id, |pl| pl.set_settings(settings))
    }

    pub fn versions(
        &self,
        id: &PlaylistId,
    ) -> Vec<crate::activity::Version> {
        self.inner.lock().playlists.get(id).map(|e| e.pl.versions()).unwrap_or_default()
    }

    pub fn restore(
        &self,
        id: &PlaylistId,
        version: &str,
    ) -> Result<()> {
        self.edit(id, |pl| pl.restore(version))
    }

    /// Directly invites a connected friend (single-use link, 7 days).
    pub fn offer(
        &self,
        id: &PlaylistId,
        user: PublicKey,
        role: Role,
    ) -> Result<()> {
        self.inner.offer_inner(id, user, role)
    }

    pub fn offers(&self) -> Vec<Invite> {
        let now = now_ms();
        let mut st = self.inner.lock();
        st.offers.retain(|i| !i.is_expired(now));
        st.offers.clone()
    }

    pub fn decline_offer(
        &self,
        id: &PlaylistId,
    ) {
        self.inner.lock().offers.retain(|i| &i.playlist != id);
        self.inner.emit(Event::PlaylistsChanged);
    }

    /// Invitation link (owner only).
    pub fn invite(
        &self,
        id: &PlaylistId,
        role: Role,
        ttl: Duration,
        single_use: bool,
    ) -> Result<String> {
        Ok(self.inner.make_invite(id, role, ttl, single_use)?.to_link())
    }
}
