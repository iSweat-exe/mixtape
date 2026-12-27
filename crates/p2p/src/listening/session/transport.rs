//! The gossip topic of the session: reading, sending, heartbeat, end.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use iroh::PublicKey;
use iroh_gossip::{Event as GossipEvent, GossipReceiver, GossipSender};
use n0_future::StreamExt;
use tokio::sync::mpsc;

use super::state::ListenState;
use crate::listen::{Envelope, Msg, SessionId};
use crate::node::{Event, Inner};
use crate::now_ms;
use crate::social::ListenRecord;

const HEARTBEAT: Duration = Duration::from_millis(1000);
/// A participant silent for this long has left the session.
const PARTICIPANT_TIMEOUT_MS: u64 = 10_000;
/// Guest: with no news from the host for this long, the session is over.
const HOST_TIMEOUT_MS: u64 = 20_000;

impl Inner {
    /// Registers the session and starts reading the topic and the heartbeat.
    pub(super) fn install_listen(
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
}
