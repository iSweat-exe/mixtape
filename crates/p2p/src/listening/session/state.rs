//! What this device knows of the session: participants, rights, playback state.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use bytes::Bytes;
use iroh::PublicKey;
use iroh_gossip::GossipSender;
use tokio::sync::mpsc;

use crate::acl::PlaylistId;
use crate::listen::{
    GuestRights, ListenStatus, Msg, PlaybackState, SessionId, SignedSessionCapability, Upcoming,
};
use crate::node::{Inner, Node};
use crate::social::Compat;
use crate::{ListenView, Participant, UpcomingView, now_ms};

#[derive(Debug, Clone)]
pub(super) struct Seen {
    pub(super) pseudo: Option<String>,
    pub(super) provider: Option<String>,
    pub(super) status: ListenStatus,
    pub(super) offset_ms: Option<i64>,
    pub(super) substitute: bool,
    /// End of validity of its capability (the host: never).
    pub(super) expires_ms: u64,
    pub(super) last_seen_ms: u64,
}

pub(crate) struct ListenState {
    pub(super) id: SessionId,
    pub(super) title: String,
    pub(super) playlist: Option<PlaylistId>,
    pub(super) host: PublicKey,
    pub(super) am_host: bool,
    /// Previous hosts, after a handover: their invitations stay valid and they stay in the
    /// session without a capability.
    pub(super) past_hosts: Vec<PublicKey>,
    pub(super) rights: GuestRights,
    pub(super) my_cap: Option<SignedSessionCapability>,
    /// Send queue: messages leave in the order they were emitted.
    pub(super) outbox: mpsc::UnboundedSender<Bytes>,
    pub(super) tasks: Vec<tokio::task::AbortHandle>,
    pub(super) seq: u64,
    pub(super) now: Option<PlaybackState>,
    pub(super) upcoming: Vec<Upcoming>,
    pub(super) others: BTreeMap<[u8; 32], (PublicKey, Seen)>,
    /// Clock sample retained: (offset, RTT).
    pub(super) clock: Option<(i64, u64)>,
    /// Last samples (offset, RTT), most recent at the end.
    pub(super) samples: VecDeque<(i64, u64)>,
    /// Last message from the host (guest).
    pub(super) host_seen_ms: u64,
    pub(super) me: Seen,
    pub(super) started_ms: u64,
    pub(super) ever: BTreeSet<[u8; 32]>,
    pub(super) first_track: Option<String>,
    pub(super) neighbors: usize,
    pub(super) pings: u32,
    /// I was this session's host (and handed over).
    pub(super) was_host: bool,
    /// A message could not be decoded (sent by a build with another protocol).
    pub(super) unreadable: bool,
}

impl ListenState {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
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

    pub(super) fn my_rights(&self) -> GuestRights {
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
    pub(super) fn hand_over(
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
    pub(super) fn verify_capability(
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

    pub(super) fn state_msg(&self) -> Msg {
        Msg::State {
            seq: self.seq,
            title: self.title.clone(),
            now: self.now.clone(),
            upcoming: self.upcoming.clone(),
            rights: self.rights,
        }
    }

    pub(super) fn presence_msg(&self) -> Msg {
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

impl Drop for ListenState {
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
    }
}

impl Node {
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
    pub(super) fn my_seen(&self) -> Seen {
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
}
