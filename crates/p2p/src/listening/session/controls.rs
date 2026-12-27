//! What the application asks of the session: playback, status, commands, rights.

use std::collections::HashMap;

use iroh::PublicKey;
use mixtape_core::TrackRef;

use crate::listen::{
    Command, GuestRights, ListenStatus, Msg, PlaybackState, Track, Upcoming, track_key,
};
use crate::node::{Event, Node};
use crate::{Error, Result, now_ms};

impl Node {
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
}
