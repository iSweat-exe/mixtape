//! Invitations and playlist offers between friends.

use super::*;

impl Inner {
    /// Offers this friend the "Friends" playlists we own.
    pub(super) fn offer_friends_playlists(
        self: &Arc<Self>,
        user: PublicKey,
    ) {
        let me = self.identity.user();
        let targets: Vec<PlaylistId> = {
            let st = self.lock();
            st.playlists
                .iter()
                .filter(|(id, e)| {
                    e.pl.acl().owner() == me
                        && e.pl.acl().role(&user).is_none()
                        && !st.social.banned.contains(&(**id, user))
                        && e.pl.settings().visibility == crate::playlist::Visibility::Friends
                        && !st.offered.contains(&(**id, *user.as_bytes()))
                })
                .map(|(id, _)| *id)
                .collect()
        };
        for id in targets {
            let _ = self.offer_inner(&id, user, Role::Editor);
        }
    }

    /// Signed invitation link, kept for counting active links.
    pub(crate) fn make_invite(
        &self,
        id: &PlaylistId,
        role: Role,
        ttl: Duration,
        single_use: bool,
    ) -> Result<Invite> {
        let mut st = self.lock();
        let e = st.playlists.get(id).ok_or(Error::UnknownPlaylist)?;
        let capability = e.pl.invite(role, ttl.as_millis() as u64, single_use)?;
        let view = e.pl.view();
        let now = now_ms();
        st.issued.retain(|(_, _, exp)| *exp > now);
        st.issued.push((
            *id,
            capability.capability.issued_at_ms,
            capability.capability.expires_at_ms,
        ));
        Ok(Invite {
            playlist: *id,
            title: view.title,
            inviter: self.pseudo.clone(),
            track_count: view.tracks.len() as u32,
            host: self.endpoint.addr(),
            capability,
        })
    }

    pub(crate) fn offer_inner(
        &self,
        id: &PlaylistId,
        user: PublicKey,
        role: Role,
    ) -> Result<()> {
        if self.lock().social.banned.contains(&(*id, user)) {
            return Err(Error::Forbidden("member banned from this playlist"));
        }
        let invite = self.make_invite(id, role, Duration::from_secs(7 * 24 * 3600), true)?;
        if self.send_to_user(&user, Frame::Offer { invite }) {
            self.lock().offered.insert((*id, *user.as_bytes()));
            Ok(())
        } else {
            Err(Error::Network("friend offline".into()))
        }
    }
}
