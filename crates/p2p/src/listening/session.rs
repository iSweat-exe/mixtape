//! Synchronized listening and social, node side.
//!
//! - The host creates a gossip topic and broadcasts the playback state (a 2 s heartbeat,
//!   and on each change). It applies votes and passes the guests' other commands to the
//!   application, if their rights allow it.
//! - A guest joins the topic through the host's device (address from the link or the
//!   invitation), announces its presence with its capability, and measures the clock offset
//!   from the host with pings (keeping the sample with the smallest RTT).
//! - Each participant checks the signature of every message and the capability of every
//!   guest: a peer that was not invited is ignored by everyone.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use iroh::PublicKey;
use iroh_gossip::{Event as GossipEvent, GossipReceiver, GossipSender, TopicId};
use mixtape_core::TrackRef;
use n0_future::StreamExt;
use tokio::sync::mpsc;

use crate::acl::PlaylistId;
use crate::listen::{
    Command, Envelope, GuestRights, ListenInvite, ListenStatus, Msg, PlaybackState, SessionId,
    SignedSessionCapability, Track, Upcoming, track_key,
};
use crate::node::{Event, Frame, Inner, Node};
use crate::social::{Compat, ListenRecord};
use crate::{Error, ListenView, Participant, Result, UpcomingView, now_ms};

const HEARTBEAT: Duration = Duration::from_millis(1000);
/// A participant silent for this long has left the session.
const PARTICIPANT_TIMEOUT_MS: u64 = 10_000;
const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
/// Validity period of a listen invitation.
const LISTEN_INVITE_TTL_MS: u64 = 6 * 3600 * 1000;
/// Guest: with no news from the host for this long, the session is over.
const HOST_TIMEOUT_MS: u64 = 20_000;
/// Clock samples kept (the best recent RTT is retained).
const CLOCK_SAMPLES: usize = 8;

#[derive(Debug, Clone)]
struct Seen {
    pseudo: Option<String>,
    provider: Option<String>,
    status: ListenStatus,
    offset_ms: Option<i64>,
    substitute: bool,
    /// End of validity of its capability (the host: never).
    expires_ms: u64,
    last_seen_ms: u64,
}

pub(crate) struct ListenState {
    id: SessionId,
    title: String,
    playlist: Option<PlaylistId>,
    host: PublicKey,
    am_host: bool,
    /// Previous hosts, after a handover: their invitations stay valid and they stay in the
    /// session without a capability.
    past_hosts: Vec<PublicKey>,
    rights: GuestRights,
    my_cap: Option<SignedSessionCapability>,
    /// Send queue: messages leave in the order they were emitted.
    outbox: mpsc::UnboundedSender<Bytes>,
    tasks: Vec<tokio::task::AbortHandle>,
    seq: u64,
    now: Option<PlaybackState>,
    upcoming: Vec<Upcoming>,
    others: BTreeMap<[u8; 32], (PublicKey, Seen)>,
    /// Clock sample retained: (offset, RTT).
    clock: Option<(i64, u64)>,
    /// Last samples (offset, RTT), most recent at the end.
    samples: std::collections::VecDeque<(i64, u64)>,
    /// Last message from the host (guest).
    host_seen_ms: u64,
    me: Seen,
    started_ms: u64,
    ever: BTreeSet<[u8; 32]>,
    first_track: Option<String>,
    neighbors: usize,
    pings: u32,
    /// I was this session's host (and handed over).
    was_host: bool,
    /// A message could not be decoded (sent by a build with another protocol).
    unreadable: bool,
}

impl ListenState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        id: SessionId,
        title: String,
        playlist: Option<PlaylistId>,
        host: PublicKey,
        my_cap: Option<SignedSessionCapability>,
        rights: GuestRights,
        sender: GossipSender,
        me: Seen,
    ) -> (Self, mpsc::UnboundedReceiver<Bytes>, GossipSender) {
        let am_host = my_cap.is_none();
        let (outbox, rx) = mpsc::unbounded_channel();
        let now = now_ms();
        (
            Self {
                id,
                title,
                playlist,
                host,
                am_host,
                past_hosts: Vec::new(),
                rights,
                my_cap,
                outbox,
                tasks: Vec::new(),
                seq: 0,
                now: None,
                upcoming: Vec::new(),
                others: BTreeMap::new(),
                // The host is its own clock.
                clock: am_host.then_some((0, 0)),
                samples: Default::default(),
                host_seen_ms: now,
                me,
                started_ms: now,
                ever: BTreeSet::new(),
                first_track: None,
                neighbors: usize::from(!am_host),
                pings: 0,
                was_host: false,
                unreadable: false,
            },
            rx,
            sender,
        )
    }

    /// Records a clock sample; the offset kept is that of the smallest RTT among the last
    /// ones (so it follows a slow drift).
    fn add_sample(
        &mut self,
        offset: i64,
        rtt: u64,
    ) -> bool {
        if self.samples.len() >= CLOCK_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back((offset, rtt));
        let best = best_sample(&self.samples);
        let changed = best != self.clock;
        self.clock = best;
        changed
    }
}

/// The sample with the smallest RTT: the most reliable.
fn best_sample(samples: &std::collections::VecDeque<(i64, u64)>) -> Option<(i64, u64)> {
    samples.iter().min_by_key(|(_, r)| *r).copied()
}

impl Drop for ListenState {
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
    }
}

impl ListenState {
    fn my_rights(&self) -> GuestRights {
        // The capability lets one in; afterwards the rights are those the host broadcasts
        // (signed) for the session, which it can change at any time.
        if self.am_host {
            GuestRights::ALL
        } else if self.my_cap.is_some() || self.was_host {
            self.rights
        } else {
            GuestRights::default()
        }
    }

    /// New host of the session: everyone recognizes it, the old one stays as a guest. The
    /// reference clock changes: the samples start again from zero.
    fn hand_over(
        &mut self,
        to: PublicKey,
        me: PublicKey,
        now: u64,
    ) {
        if to == self.host {
            return;
        }
        let old = std::mem::replace(&mut self.host, to);
        if !self.past_hosts.contains(&old) {
            self.past_hosts.push(old);
        }
        self.was_host |= old == me;
        self.am_host = to == me;
        self.host_seen_ms = now;
        self.samples.clear();
        self.pings = 0;
        self.clock = self.am_host.then_some((0, 0));
        if self.am_host {
            // Its first state must come before the old host's last one.
            self.seq += 1;
        }
    }

    /// Capability signed by the current host or by a previous host.
    fn verify_capability(
        &self,
        cap: &SignedSessionCapability,
        user: &PublicKey,
        now: u64,
    ) -> Option<u64> {
        std::iter::once(&self.host)
            .chain(&self.past_hosts)
            .any(|h| cap.verify(&self.id, h, user, now).is_ok())
            .then_some(cap.capability.expires_at_ms)
    }

    fn state_msg(&self) -> Msg {
        Msg::State {
            seq: self.seq,
            title: self.title.clone(),
            now: self.now.clone(),
            upcoming: self.upcoming.clone(),
            rights: self.rights,
        }
    }

    fn presence_msg(&self) -> Msg {
        Msg::Presence {
            capability: self.my_cap.clone(),
            pseudo: self.me.pseudo.clone(),
            provider: self.me.provider.clone(),
            status: self.me.status,
            offset_ms: self.me.offset_ms,
            substitute: self.me.substitute,
        }
    }
}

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

    /// Host: new playback state and upcoming tracks (votes are kept).
    pub fn publish_playback(
        &self,
        now: Option<PlaybackState>,
        upcoming: Vec<TrackRef>,
    ) {
        let msg = {
            let mut st = self.inner.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.am_host) else {
                return;
            };
            let mut votes: HashMap<String, Vec<PublicKey>> =
                l.upcoming.drain(..).map(|u| (track_key(&u.track.0), u.votes)).collect();
            l.upcoming = upcoming
                .into_iter()
                .filter(|t| t.provider.is_shareable())
                .map(|t| Upcoming {
                    votes: votes.remove(&track_key(&t)).unwrap_or_default(),
                    track: Track(t),
                })
                .collect();
            let now = now.filter(|n| n.track.0.provider.is_shareable());
            if l.first_track.is_none() {
                l.first_track = now.as_ref().and_then(|n| n.track.0.title.clone());
            }
            l.me.status = match &now {
                Some(n) if n.playing => ListenStatus::Listening,
                _ => ListenStatus::Paused,
            };
            l.now = now;
            l.seq += 1;
            l.state_msg()
        };
        self.inner.listen_send(msg);
        self.inner.emit(Event::ListenChanged);
    }

    /// Guest: where I am (sent at once if the state changes, then on each heartbeat).
    pub fn report_listen_status(
        &self,
        status: ListenStatus,
        offset_ms: Option<i64>,
        provider: Option<String>,
        substitute: bool,
    ) {
        let msg = {
            let mut st = self.inner.lock();
            let Some(l) = st.listen.as_mut() else { return };
            let changed =
                l.me.status != status || l.me.provider != provider || l.me.substitute != substitute;
            l.me.status = status;
            l.me.offset_ms = offset_ms;
            l.me.provider = provider;
            l.me.substitute = substitute;
            changed.then(|| l.presence_msg())
        };
        if let Some(msg) = msg {
            self.inner.listen_send(msg);
            self.inner.emit(Event::ListenChanged);
        }
    }

    /// A participant's command. On the host, only votes pass through here (the rest it does
    /// on its own player).
    pub fn listen_command(
        &self,
        cmd: Command,
    ) -> Result<()> {
        let (am_host, rights) = {
            let st = self.inner.lock();
            let l = st.listen.as_ref().ok_or(Error::Forbidden("no session"))?;
            (l.am_host, l.my_rights())
        };
        if !rights.allows(&cmd) {
            return Err(Error::Forbidden("the host has not granted this right"));
        }
        if am_host {
            if let Command::Vote(key) = cmd {
                self.inner.apply_vote(self.inner.identity.user(), &key);
            }
            return Ok(());
        }
        self.inner.listen_send(Msg::Command { cmd });
        Ok(())
    }

    /// Host: asks a drifted guest to resynchronize.
    pub fn resync(
        &self,
        user: PublicKey,
    ) {
        self.inner.listen_send(Msg::Resync { user });
    }

    /// Host: changes what guests can do.
    pub fn set_listen_rights(
        &self,
        rights: GuestRights,
    ) {
        let msg = {
            let mut st = self.inner.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.am_host) else {
                return;
            };
            l.rights = rights;
            l.seq += 1;
            l.state_msg()
        };
        self.inner.listen_send(msg);
        self.inner.emit(Event::ListenChanged);
    }

    /// Host: hands over to a present participant, who now drives playback; we stay in the
    /// session as a guest.
    pub fn transfer_host(
        &self,
        to: PublicKey,
    ) -> Result<()> {
        {
            let st = self.inner.lock();
            let l = st
                .listen
                .as_ref()
                .filter(|l| l.am_host)
                .ok_or(Error::Forbidden("only the host can hand over"))?;
            if !l.others.contains_key(to.as_bytes()) {
                return Err(Error::Forbidden("this participant is no longer there"));
            }
        }
        // Signed as host, before ceasing to be one.
        self.inner.listen_send(Msg::Handover { to });
        {
            let mut st = self.inner.lock();
            if let Some(l) = st.listen.as_mut() {
                l.hand_over(to, self.inner.identity.user(), now_ms());
            }
        }
        self.inner.emit(Event::ListenChanged);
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

    pub fn listening(&self) -> Option<ListenView> {
        let st = self.inner.lock();
        let l = st.listen.as_ref()?;
        let me = self.inner.identity.user();
        let mut participants = vec![Participant {
            user: me,
            pseudo: l.me.pseudo.clone(),
            provider: l.me.provider.clone(),
            status: l.me.status,
            offset_ms: if l.am_host { Some(0) } else { l.me.offset_ms },
            substitute: l.me.substitute,
            is_host: l.am_host,
            is_me: true,
            rights: l.my_rights(),
            compat: Compat::Compatible,
            app_version: Some(crate::APP_VERSION.to_owned()),
        }];
        participants.extend(l.others.values().map(|(user, s)| Participant {
            user: *user,
            pseudo: s.pseudo.clone(),
            provider: s.provider.clone(),
            status: s.status,
            offset_ms: if *user == l.host { Some(0) } else { s.offset_ms },
            substitute: s.substitute,
            is_host: *user == l.host,
            is_me: false,
            rights: if *user == l.host { GuestRights::ALL } else { l.rights },
            compat: st.presence.get(user).map_or(Compat::Compatible, |p| Compat::of(p.proto)),
            app_version:
                st.presence.get(user).map(|p| p.app_version.clone()).filter(|v| !v.is_empty()),
        }));
        participants.sort_by_key(|p| (!p.is_host, !p.is_me));
        Some(ListenView {
            id: l.id,
            title: l.title.clone(),
            playlist: l.playlist,
            host: l.host,
            am_host: l.am_host,
            rights: l.rights,
            my_rights: l.my_rights(),
            now: l.now.clone(),
            clock_offset_ms: l.clock.map(|(o, _)| o),
            upcoming: l
                .upcoming
                .iter()
                .map(|u| UpcomingView {
                    track: u.track.0.clone(),
                    votes: u.votes.len(),
                    voted_by_me: u.votes.contains(&me),
                })
                .collect(),
            participants,
            connected: l.am_host || l.neighbors > 0,
            started_ms: l.started_ms,
            unreadable: l.unreadable,
        })
    }
}

impl Inner {
    fn my_seen(&self) -> Seen {
        // The service is unknown until the app reports what is actually playing: the
        // first connected service is not what this device listens through.
        Seen {
            pseudo: self.pseudo(),
            provider: None,
            status: ListenStatus::Paused,
            offset_ms: None,
            substitute: false,
            expires_ms: u64::MAX,
            last_seen_ms: now_ms(),
        }
    }

    /// Registers the session and starts reading the topic and the heartbeat.
    fn install_listen(
        self: &Arc<Self>,
        mut st: ListenState,
        mut receiver: GossipReceiver,
        sender: GossipSender,
        mut outbox: mpsc::UnboundedReceiver<Bytes>,
    ) {
        let id = st.id;
        // A single sender: messages keep the order they were emitted in.
        let writer = tokio::spawn(async move {
            while let Some(bytes) = outbox.recv().await {
                let _ = sender.broadcast(bytes).await;
            }
        });
        let reader = {
            let inner = Arc::downgrade(self);
            tokio::spawn(async move {
                while let Some(ev) = receiver.next().await {
                    let Some(inner) = inner.upgrade() else { break };
                    match ev {
                        Ok(GossipEvent::Received(m)) => inner.on_gossip(id, &m.content),
                        Ok(GossipEvent::NeighborUp(_)) => inner.neighbors(id, 1),
                        Ok(GossipEvent::NeighborDown(_)) => inner.neighbors(id, -1),
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            })
        };
        let beat = {
            let inner = Arc::downgrade(self);
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(HEARTBEAT);
                let mut n: u64 = 0;
                loop {
                    tick.tick().await;
                    let Some(inner) = inner.upgrade() else { break };
                    if !inner.heartbeat(id, n) {
                        break;
                    }
                    n += 1;
                }
            })
        };
        // The sender is not aborted: it stops on its own when the session (and its queue)
        // disappears, after sending the last message ("session end", "departure"), otherwise
        // that message would be lost on the way.
        drop(writer);
        st.tasks = vec![reader.abort_handle(), beat.abort_handle()];
        let first = if st.am_host { st.state_msg() } else { st.presence_msg() };
        self.lock().listen = Some(st);
        self.listen_send(first);
        self.emit(Event::ListenChanged);
    }

    fn neighbors(
        &self,
        id: SessionId,
        delta: i32,
    ) {
        let mut st = self.lock();
        if let Some(l) = st.listen.as_mut().filter(|l| l.id == id) {
            l.neighbors = (l.neighbors as i32 + delta).max(0) as usize;
        }
        drop(st);
        self.emit(Event::ListenChanged);
    }

    /// Signs and broadcasts a message on the current session's topic.
    pub(crate) fn listen_send(
        &self,
        msg: Msg,
    ) {
        let st = self.lock();
        let Some(l) = st.listen.as_ref() else { return };
        let env =
            Envelope::sign(l.id, self.identity.cert().clone(), self.identity.device_secret(), msg);
        let _ = l.outbox.send(Bytes::from(env.to_bytes()));
    }

    /// Heartbeat: state (host), presence and pings (guest), departures.
    /// Returns `false` if the session no longer exists.
    fn heartbeat(
        &self,
        id: SessionId,
        n: u64,
    ) -> bool {
        let now = now_ms();
        let (msgs, gone) = {
            let mut st = self.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.id == id) else {
                return false;
            };
            // Silent host (closed without warning): the session is over.
            if !l.am_host && now.saturating_sub(l.host_seen_ms) > HOST_TIMEOUT_MS {
                drop(st);
                self.end_listen();
                return false;
            }
            let before = l.others.len();
            // Gone, or whose invitation has expired.
            l.others.retain(|_, (_, s)| {
                now.saturating_sub(s.last_seen_ms) < PARTICIPANT_TIMEOUT_MS && now < s.expires_ms
            });
            let gone = l.others.len() != before;
            let mut msgs = Vec::new();
            if n.is_multiple_of(2) {
                msgs.push(if l.am_host { l.state_msg() } else { l.presence_msg() });
                if l.am_host {
                    msgs.push(l.presence_msg());
                }
            }
            // Tight pings at the start (first samples), then spaced out.
            if !l.am_host && (l.pings < 6 || n.is_multiple_of(10)) {
                l.pings += 1;
                msgs.push(Msg::Ping { nonce: n, t0: now });
            }
            (msgs, gone)
        };
        for m in msgs {
            self.listen_send(m);
        }
        if gone {
            self.emit(Event::ListenChanged);
        }
        true
    }

    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "message check: a single sequence of checks"
    )]
    fn on_gossip(
        &self,
        id: SessionId,
        bytes: &[u8],
    ) {
        let Ok(env) = Envelope::from_bytes(bytes) else {
            // Not readable here: most likely a build with a different protocol (a new message
            // or a service we do not know). Say so instead of staying silent.
            let newly = {
                let mut st = self.lock();
                st.listen.as_mut().filter(|l| l.id == id).is_some_and(|l| {
                    let first = !l.unreadable;
                    l.unreadable = true;
                    first
                })
            };
            if newly {
                self.emit(Event::ListenChanged);
            }
            return;
        };
        if env.verify(&id).is_err() || env.cert.device == self.identity.device() {
            return;
        }
        let user = env.cert.user;
        let now = now_ms();
        let mut events = Vec::new();
        let mut reply = None;
        let mut end = false;
        {
            let mut st = self.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.id == id) else {
                return;
            };
            let is_host = user == l.host;
            if is_host {
                l.host_seen_ms = now;
            }
            // A guest must be known (capability verified) to be listened to.
            let known = is_host || l.others.contains_key(user.as_bytes());
            match env.msg {
                Msg::State { seq, title, now: playing, upcoming, rights } if is_host => {
                    if seq >= l.seq {
                        let resync = playing.as_ref().map(|p| (&p.track, p.playing))
                            != l.now.as_ref().map(|p| (&p.track, p.playing));
                        l.seq = seq;
                        l.title = title;
                        if l.first_track.is_none() {
                            l.first_track = playing.as_ref().and_then(|p| p.track.0.title.clone());
                        }
                        l.now = playing;
                        l.upcoming = upcoming;
                        l.rights = rights;
                        events.push(Event::ListenChanged);
                        if resync {
                            events.push(Event::ListenResync);
                        }
                    }
                }
                Msg::Presence { capability, pseudo, provider, status, offset_ms, substitute } => {
                    // Admitted: the host, or a guest whose capability is valid.
                    let expires = if is_host || l.past_hosts.contains(&user) {
                        Some(u64::MAX)
                    } else if let Some((_, s)) = l.others.get(user.as_bytes()) {
                        Some(s.expires_ms)
                    } else {
                        capability.and_then(|c| l.verify_capability(&c, &user, now))
                    };
                    if let Some(expires_ms) = expires.filter(|e| now < *e) {
                        let fresh = !l.others.contains_key(user.as_bytes());
                        l.others.insert(
                            *user.as_bytes(),
                            (
                                user,
                                Seen {
                                    pseudo,
                                    provider,
                                    status,
                                    offset_ms,
                                    substitute,
                                    expires_ms,
                                    last_seen_ms: now,
                                },
                            ),
                        );
                        l.ever.insert(*user.as_bytes());
                        events.push(Event::ListenChanged);
                        if fresh && l.am_host {
                            // The newcomer gets the state without waiting for the heartbeat.
                            reply = Some(l.state_msg());
                        } else if fresh && l.was_host {
                            // Arrived through the former host's invitation: it still takes
                            // them for the host, so we tell it again who it was handed to.
                            reply = Some(Msg::Handover { to: l.host });
                        }
                    }
                }
                Msg::Command { cmd } if l.am_host && known => {
                    let allowed = l.rights.allows(&cmd);
                    if allowed {
                        match cmd {
                            Command::Vote(key) => {
                                drop(st);
                                self.apply_vote(user, &key);
                                return;
                            }
                            cmd => {
                                let pseudo = l
                                    .others
                                    .get(user.as_bytes())
                                    .and_then(|(_, s)| s.pseudo.clone());
                                events.push(Event::ListenCommand { from: user, pseudo, cmd });
                            }
                        }
                    }
                }
                Msg::Ping { nonce, t0 } if l.am_host && known => {
                    reply = Some(Msg::Pong { to: env.cert.device, nonce, t0, t1: now });
                }
                Msg::Pong { to, t0, t1, .. } if is_host && to == self.identity.device() => {
                    let rtt = now.saturating_sub(t0);
                    let offset = t1 as i64 - (t0 + rtt / 2) as i64;
                    if l.add_sample(offset, rtt) {
                        events.push(Event::ListenChanged);
                    }
                }
                Msg::Resync { user: target } if is_host && target == self.identity.user() => {
                    events.push(Event::ListenResync);
                }
                Msg::Leave => {
                    if l.others.remove(user.as_bytes()).is_some() {
                        events.push(Event::ListenChanged);
                    }
                }
                Msg::End if is_host => end = true,
                Msg::Handover { to } if is_host => {
                    l.hand_over(to, self.identity.user(), now);
                    events.push(Event::ListenChanged);
                    if l.am_host {
                        // First state of the new host, without waiting for the heartbeat.
                        reply = Some(l.state_msg());
                    }
                }
                _ => {}
            }
            if let Some((_, s)) = l.others.get_mut(user.as_bytes()) {
                s.last_seen_ms = now;
            }
        }
        if let Some(m) = reply {
            self.listen_send(m);
        }
        if end {
            self.end_listen();
            return;
        }
        for e in events {
            self.emit(e);
        }
    }

    fn apply_vote(
        &self,
        user: PublicKey,
        key: &str,
    ) {
        let msg = {
            let mut st = self.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.am_host) else {
                return;
            };
            let Some(u) = l.upcoming.iter_mut().find(|u| track_key(&u.track.0) == key) else {
                return;
            };
            match u.votes.iter().position(|v| *v == user) {
                Some(i) => {
                    u.votes.remove(i);
                }
                None => u.votes.push(user),
            }
            l.seq += 1;
            l.state_msg()
        };
        self.listen_send(msg);
        self.emit(Event::ListenChanged);
    }

    /// Closes the local session and logs it in the journal if we listened together.
    pub(crate) fn end_listen(&self) {
        let ended = self.lock().listen.take();
        let Some(l) = ended else { return };
        let minutes = (now_ms().saturating_sub(l.started_ms) / 60_000) as u32;
        let users: Vec<PublicKey> =
            l.ever.iter().filter_map(|b| PublicKey::from_bytes(b).ok()).collect();
        if minutes >= 1 && !users.is_empty() {
            let mut st = self.lock();
            st.social.listens.push(ListenRecord {
                title: l.first_track.clone().unwrap_or_else(|| l.title.clone()),
                users,
                started_ms: l.started_ms,
                minutes,
                playlist: l.playlist,
            });
            self.save_social(&st.social);
        }
        drop(l);
        self.emit(Event::ListenEnded);
        self.emit(Event::ListenChanged);
    }

    /// Listen invitation received from a friend through a sync connection.
    pub(crate) fn on_listen_invite(
        &self,
        from_user: PublicKey,
        invite: ListenInvite,
    ) {
        let me = self.identity.user();
        if invite.host_user != from_user
            || invite
                .capability
                .verify(&invite.session, &invite.host_user, &me, now_ms())
                .is_err()
        {
            return;
        }
        {
            let mut st = self.lock();
            if st.listen.as_ref().is_some_and(|l| l.id == invite.session)
                || st.listen_invites.iter().any(|i| i.session == invite.session)
            {
                return;
            }
            if st.listen_invites.len() >= crate::node::MAX_PENDING {
                st.listen_invites.remove(0);
            }
            st.listen_invites.push(invite.clone());
        }
        self.emit(Event::ListenInvited(invite));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_follows_the_best_recent_sample() {
        let mut w: std::collections::VecDeque<(i64, u64)> = Default::default();
        assert_eq!(best_sample(&w), None);
        w.extend([(30, 80), (12, 20), (40, 90)]);
        assert_eq!(best_sample(&w), Some((12, 20)));
        // The best sample leaves the window: we follow the next ones.
        w.pop_front();
        w.pop_front();
        w.push_back((15, 35));
        assert_eq!(best_sample(&w), Some((15, 35)));
    }
}
