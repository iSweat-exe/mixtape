//! What comes from the other participants: messages of the topic, and invitations.

use iroh::PublicKey;

use super::state::{ListenState, Seen};
use crate::listen::{
    Command, Envelope, GuestRights, ListenInvite, Msg, PlaybackState, SessionId, Upcoming,
    track_key,
};
use crate::node::{Event, Inner};
use crate::now_ms;

/// Who sent a message, already verified, and when it arrived.
struct Sender {
    user: PublicKey,
    device: PublicKey,
    is_host: bool,
    /// The host, or a guest whose capability was verified: the only ones listened to.
    known: bool,
    now: u64,
}

/// What a message leads to, once the state is no longer locked.
#[derive(Default)]
struct Outcome {
    events: Vec<Event>,
    reply: Option<Msg>,
    vote: Option<String>,
    end: bool,
}

impl Outcome {
    fn event(event: Event) -> Self {
        Self { events: vec![event], ..Self::default() }
    }

    /// The view changed, if `changed`.
    fn changed(changed: bool) -> Self {
        if changed { Self::event(Event::ListenChanged) } else { Self::default() }
    }

    fn reply(msg: Msg) -> Self {
        Self { reply: Some(msg), ..Self::default() }
    }
}

impl ListenState {
    /// `me` and `my_device`: who reads the message.
    fn receive(
        &mut self,
        msg: Msg,
        from: &Sender,
        me: PublicKey,
        my_device: PublicKey,
    ) -> Outcome {
        if from.is_host {
            self.host_seen_ms = from.now;
        }
        let outcome = match msg {
            Msg::State { seq, title, now, upcoming, rights } if from.is_host => {
                self.on_state(seq, title, now, upcoming, rights)
            }
            Msg::Presence { .. } => self.on_presence(msg, from),
            Msg::Command { cmd } if self.am_host && from.known => self.on_command(cmd, from),
            Msg::Ping { nonce, t0 } if self.am_host && from.known => {
                Outcome::reply(Msg::Pong { to: from.device, nonce, t0, t1: from.now })
            }
            Msg::Pong { to, t0, t1, .. } if from.is_host && to == my_device => {
                self.on_pong(t0, t1, from.now)
            }
            Msg::Resync { user } if from.is_host && user == me => {
                Outcome::event(Event::ListenResync)
            }
            Msg::Leave => Outcome::changed(self.others.remove(from.user.as_bytes()).is_some()),
            Msg::End if from.is_host => Outcome { end: true, ..Outcome::default() },
            Msg::Handover { to } if from.is_host => self.on_handover(to, me, from.now),
            // From someone who may not say it, or for someone else.
            _ => Outcome::default(),
        };
        if let Some((_, seen)) = self.others.get_mut(from.user.as_bytes()) {
            seen.last_seen_ms = from.now;
        }
        outcome
    }

    fn on_state(
        &mut self,
        seq: u64,
        title: String,
        now: Option<PlaybackState>,
        upcoming: Vec<Upcoming>,
        rights: GuestRights,
    ) -> Outcome {
        if seq < self.seq {
            return Outcome::default();
        }
        let playing =
            |state: &Option<PlaybackState>| state.as_ref().map(|p| (p.track.clone(), p.playing));
        let resync = playing(&now) != playing(&self.now);
        self.seq = seq;
        self.title = title;
        if self.first_track.is_none() {
            self.first_track = now.as_ref().and_then(|p| p.track.0.title.clone());
        }
        self.now = now;
        self.upcoming = upcoming;
        self.rights = rights;
        let mut outcome = Outcome::changed(true);
        if resync {
            outcome.events.push(Event::ListenResync);
        }
        outcome
    }

    fn on_presence(
        &mut self,
        msg: Msg,
        from: &Sender,
    ) -> Outcome {
        let Msg::Presence { capability, pseudo, provider, status, offset_ms, substitute } = msg
        else {
            return Outcome::default();
        };
        let user = from.user;
        // Admitted: the host, or a guest whose capability is valid.
        let expires = if from.is_host || self.past_hosts.contains(&user) {
            Some(u64::MAX)
        } else if let Some((_, seen)) = self.others.get(user.as_bytes()) {
            Some(seen.expires_ms)
        } else {
            capability.and_then(|c| self.verify_capability(&c, &user, from.now))
        };
        let Some(expires_ms) = expires.filter(|e| from.now < *e) else {
            return Outcome::default();
        };
        let seen = Seen {
            pseudo,
            provider,
            status,
            offset_ms,
            substitute,
            expires_ms,
            last_seen_ms: from.now,
        };
        let fresh = self.others.insert(*user.as_bytes(), (user, seen)).is_none();
        self.ever.insert(*user.as_bytes());
        let mut outcome = Outcome::changed(true);
        if fresh && self.am_host {
            // The newcomer gets the state without waiting for the heartbeat.
            outcome.reply = Some(self.state_msg());
        } else if fresh && self.was_host {
            // Arrived through the former host's invitation: it still takes them for the
            // host, so we tell it again who it was handed to.
            outcome.reply = Some(Msg::Handover { to: self.host });
        }
        outcome
    }

    fn on_command(
        &self,
        cmd: Command,
        from: &Sender,
    ) -> Outcome {
        if !self.rights.allows(&cmd) {
            return Outcome::default();
        }
        if let Command::Vote(key) = cmd {
            return Outcome { vote: Some(key), ..Outcome::default() };
        }
        let pseudo =
            self.others.get(from.user.as_bytes()).and_then(|(_, seen)| seen.pseudo.clone());
        Outcome::event(Event::ListenCommand { from: from.user, pseudo, cmd })
    }

    fn on_pong(
        &mut self,
        t0: u64,
        t1: u64,
        now: u64,
    ) -> Outcome {
        let rtt = now.saturating_sub(t0);
        let offset = t1 as i64 - (t0 + rtt / 2) as i64;
        Outcome::changed(self.add_sample(offset, rtt))
    }

    fn on_handover(
        &mut self,
        to: PublicKey,
        me: PublicKey,
        now: u64,
    ) -> Outcome {
        self.hand_over(to, me, now);
        let mut outcome = Outcome::changed(true);
        // First state of the new host, without waiting for the heartbeat.
        outcome.reply = self.am_host.then(|| self.state_msg());
        outcome
    }
}

impl Inner {
    pub(super) fn on_gossip(
        &self,
        id: SessionId,
        bytes: &[u8],
    ) {
        let Ok(env) = Envelope::from_bytes(bytes) else {
            self.unreadable_message(id);
            return;
        };
        if env.verify(&id).is_err() || env.cert.device == self.identity.device() {
            return;
        }
        let user = env.cert.user;
        let outcome = {
            let mut st = self.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.id == id) else {
                return;
            };
            let is_host = user == l.host;
            let from = Sender {
                user,
                device: env.cert.device,
                is_host,
                known: is_host || l.others.contains_key(user.as_bytes()),
                now: now_ms(),
            };
            l.receive(env.msg, &from, self.identity.user(), self.identity.device())
        };
        if let Some(key) = outcome.vote {
            self.apply_vote(user, &key);
        }
        if let Some(msg) = outcome.reply {
            self.listen_send(msg);
        }
        if outcome.end {
            self.end_listen();
        }
        for event in outcome.events {
            self.emit(event);
        }
    }

    /// Most likely a build with a different protocol (a new message or a service we do not
    /// know). Said once instead of staying silent.
    fn unreadable_message(
        &self,
        id: SessionId,
    ) {
        let first = {
            let mut st = self.lock();
            let session = st.listen.as_mut().filter(|l| l.id == id);
            session.is_some_and(|l| !std::mem::replace(&mut l.unreadable, true))
        };
        if first {
            self.emit(Event::ListenChanged);
        }
    }

    pub(super) fn apply_vote(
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
