//! Routing of frames and invitations to peers, and what is learned from them.

use super::*;

impl Inner {
    /// Remembers a device's address for key-only connections (gossip).
    pub(crate) fn remember_addr(
        &self,
        addr: EndpointAddr,
    ) {
        if !addr.is_empty() && addr.id != self.identity.device() {
            self.memory.add_endpoint_info(addr);
        }
    }

    /// Sends a frame to each connected device of a user (once per device). Returns `false` if
    /// none is connected.
    pub(crate) fn send_to_user(
        &self,
        user: &PublicKey,
        frame: Frame,
    ) -> bool {
        self.send_where(|_, s| &s.user == user, frame) > 0
    }

    /// Sends a frame to each connected device, once.
    pub(crate) fn send_to_all(
        &self,
        frame: Frame,
    ) {
        self.send_where(|_, _| true, frame);
    }

    /// Sends a frame to the chosen sessions, once per device. Returns the number of devices
    /// reached.
    pub(super) fn send_where(
        &self,
        pick: impl Fn(&(PlaylistId, PublicKey), &Session) -> bool,
        frame: Frame,
    ) -> usize {
        let st = self.lock();
        let mut done = HashSet::new();
        for (key, s) in &st.sessions {
            if pick(key, s) && done.insert(*key.1.as_bytes()) {
                let _ = s.tx.send(frame.clone());
            }
        }
        done.len()
    }

    /// Remembers the playlist's device addresses (except ours) and forwards the new ones to
    /// connected peers.
    pub(super) fn learn(
        &self,
        id: &PlaylistId,
        addrs: impl IntoIterator<Item = EndpointAddr>,
    ) {
        let me = self.identity.device();
        let mut fresh = Vec::new();
        {
            let mut st = self.lock();
            let Some(entry) = st.playlists.get_mut(id) else {
                return;
            };
            let devices: HashSet<[u8; 32]> =
                entry.pl.devices().iter().map(|(d, _)| *d.as_bytes()).collect();
            for addr in addrs {
                if addr.id == me || addr.is_empty() || !devices.contains(addr.id.as_bytes()) {
                    continue;
                }
                if entry.hints.len() >= MAX_HINTS && !entry.hints.iter().any(|h| h.id == addr.id) {
                    continue;
                }
                self.memory.add_endpoint_info(addr.clone());
                match entry.hints.iter_mut().find(|h| h.id == addr.id) {
                    Some(h) if *h == addr => continue,
                    Some(h) => *h = addr.clone(),
                    None => entry.hints.push(addr.clone()),
                }
                fresh.push(addr);
            }
            if !fresh.is_empty() {
                self.save(entry);
            }
        }
        if !fresh.is_empty() {
            self.broadcast(id, None, Frame::Peers { addrs: fresh });
        }
    }

    /// Devices to reach: known, not us, without a session or a recent attempt.
    pub(super) fn targets(
        &self,
        force: bool,
    ) -> Vec<(PlaylistId, EndpointAddr)> {
        if !self.online.load(Ordering::SeqCst) {
            return Vec::new();
        }
        let me = self.identity.device();
        let now = now_ms();
        let st = self.lock();
        let mut out = Vec::new();
        for (id, entry) in &st.playlists {
            // Removed from it: nobody would answer us.
            if entry.pl.is_removed(&self.identity.user()) {
                continue;
            }
            for (device, _) in entry.pl.devices() {
                let key = (*id, device);
                if device == me || st.sessions.contains_key(&key) || st.connecting.contains(&key) {
                    continue;
                }
                if !force
                    && let Some((at, _)) = st.attempts.get(&key)
                    && now.saturating_sub(*at) < RETRY_AFTER_MS
                {
                    continue;
                }
                let addr = entry
                    .hints
                    .iter()
                    .find(|a| a.id == device)
                    .cloned()
                    .unwrap_or_else(|| EndpointAddr::new(device));
                out.push((*id, addr));
            }
        }
        out
    }

    /// Sends a frame to all connected peers of a playlist, except `except`.
    pub(super) fn broadcast(
        &self,
        id: &PlaylistId,
        except: Option<PublicKey>,
        frame: Frame,
    ) {
        self.send_where(|(p, device), _| p == id && Some(*device) != except, frame);
    }
}
