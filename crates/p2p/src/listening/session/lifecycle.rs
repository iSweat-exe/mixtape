//! Starting, joining and leaving a session; links and invitations.

use std::time::Duration;

use iroh::PublicKey;
use iroh_gossip::TopicId;

use super::state::{ListenState, Seen};
use crate::acl::PlaylistId;
use crate::listen::{
    GuestRights, ListenInvite, ListenStatus, Msg, SessionId, SignedSessionCapability,
};
use crate::node::{Event, Frame, Node};
use crate::{Error, Result, now_ms};

const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
/// Validity period of a listen invitation.
const LISTEN_INVITE_TTL_MS: u64 = 6 * 3600 * 1000;

impl Node {
    /// Starts a session that this device hosts.
    pub async fn start_listening(
        &self,
        title: &str,
        playlist: Option<PlaylistId>,
        rights: GuestRights,
    ) -> Result<SessionId> {
        self.leave_listening();
        let id = SessionId::random();
        let topic = self
            .inner
            .gossip
            .subscribe(TopicId::from_bytes(id.0), Vec::new())
            .await
            .map_err(|e| Error::Network(e.to_string()))?;
        let (sender, receiver) = topic.split();
        let me = &self.inner.identity;
        let (st, outbox, sender) = ListenState::new(
            id,
            title.to_owned(),
            playlist,
            me.user(),
            None,
            rights,
            sender,
            self.inner.my_seen(),
        );
        self.inner.install_listen(st, receiver, sender, outbox);
        Ok(id)
    }

    fn listen_invite_for(
        &self,
        guest: Option<PublicKey>,
        ttl_ms: u64,
    ) -> Result<ListenInvite> {
        let st = self.inner.lock();
        let l = st
            .listen
            .as_ref()
            .filter(|l| l.am_host)
            .ok_or(Error::Forbidden("only the host can invite"))?;
        Ok(ListenInvite {
            session: l.id,
            host_user: self.inner.identity.user(),
            host_pseudo: self.inner.pseudo(),
            host: self.inner.endpoint.addr(),
            title: l.title.clone(),
            playlist: l.playlist,
            capability: SignedSessionCapability::issue(
                self.inner.identity.user_secret(),
                l.id,
                guest,
                l.rights,
                now_ms().saturating_add(ttl_ms),
            ),
        })
    }

    /// Invitation link to the current session (host only).
    pub fn listen_link(
        &self,
        ttl: Duration,
    ) -> Result<String> {
        Ok(self.listen_invite_for(None, ttl.as_millis() as u64)?.to_link())
    }

    /// Invites a connected friend: the invitation goes through our sync connections, and they
    /// receive it as a notification.
    pub fn invite_to_listen(
        &self,
        user: PublicKey,
    ) -> Result<()> {
        let invite = self.listen_invite_for(Some(user), LISTEN_INVITE_TTL_MS)?;
        let sent = self.inner.send_to_user(&user, Frame::ListenInvite { invite });
        if sent { Ok(()) } else { Err(Error::Network("friend offline".into())) }
    }

    /// Listen invitations received and not yet handled.
    pub fn listen_invites(&self) -> Vec<ListenInvite> {
        let now = now_ms();
        let mut st = self.inner.lock();
        st.listen_invites.retain(|i| !i.is_expired(now));
        st.listen_invites.clone()
    }

    pub fn decline_listen_invite(
        &self,
        id: &SessionId,
    ) {
        self.inner.lock().listen_invites.retain(|i| &i.session != id);
        self.inner.emit(Event::ListenChanged);
    }

    /// Joins a session from a `mixtape://listen/…` link.
    pub async fn join_listening_link(
        &self,
        link: &str,
    ) -> Result<()> {
        let link = self.full_link(crate::listen::LISTEN_SCHEME, link).await?;
        self.join_listening(ListenInvite::parse(&link)?).await
    }

    /// Joins a session: checks the capability, then enters the topic through the host's
    /// device.
    pub async fn join_listening(
        &self,
        invite: ListenInvite,
    ) -> Result<()> {
        let me = self.inner.identity.clone();
        invite
            .capability
            .verify(&invite.session, &invite.host_user, &me.user(), now_ms())?;
        if !self.is_online() {
            return Err(Error::Network("offline".into()));
        }
        self.leave_listening();
        self.inner.remember_addr(invite.host.clone());
        let topic = tokio::time::timeout(
            JOIN_TIMEOUT,
            self.inner
                .gossip
                .subscribe_and_join(TopicId::from_bytes(invite.session.0), vec![invite.host.id]),
        )
        .await
        .map_err(|_| Error::Network("the host does not respond".into()))?
        .map_err(|e| Error::Network(e.to_string()))?;
        let (sender, receiver) = topic.split();
        let (st, outbox, sender) = ListenState::new(
            invite.session,
            invite.title.clone(),
            invite.playlist,
            invite.host_user,
            Some(invite.capability.clone()),
            invite.capability.capability.rights,
            sender,
            Seen { status: ListenStatus::Buffering, ..self.inner.my_seen() },
        );
        self.inner.lock().listen_invites.retain(|i| i.session != invite.session);
        self.inner.install_listen(st, receiver, sender, outbox);
        Ok(())
    }

    /// Leaves the session (the host ends it for everyone).
    pub fn leave_listening(&self) {
        let am_host = match self.inner.lock().listen.as_ref() {
            Some(l) => l.am_host,
            None => return,
        };
        self.inner.listen_send(if am_host { Msg::End } else { Msg::Leave });
        self.inner.end_listen();
    }
}
