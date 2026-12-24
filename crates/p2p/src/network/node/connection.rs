//! Connections between devices: dial, accept, admit and the per-peer session loop.

use super::*;

/// Handshake that the other side did not answer in a way we understand: another version of
/// the app, almost always.
const INCOMPATIBLE: &str = "incompatible version of Mixtape on the other device";

impl Inner {
    pub(super) fn hello(
        &self,
        id: &PlaylistId,
        join: Option<AclEntry>,
    ) -> Result<Frame> {
        let st = self.lock();
        let e = st.playlists.get(id).ok_or(Error::UnknownPlaylist)?;
        Ok(Frame::Hello {
            playlist: *id,
            cert: self.identity.cert().clone(),
            addr: self.endpoint.addr(),
            join,
            vv: e.pl.version_vector(),
            acl_ids: e.pl.acl_ids(),
        })
    }

    /// Client side: connects, does the handshake, then keeps the session.
    pub(super) async fn connect(
        self: Arc<Self>,
        id: PlaylistId,
        addr: EndpointAddr,
        join: Option<AclEntry>,
    ) -> Result<()> {
        let device = addr.id;
        let key = (id, device);
        {
            let mut st = self.lock();
            if st.sessions.contains_key(&key) || !st.connecting.insert(key) {
                return Ok(());
            }
            st.attempts.insert(key, (now_ms(), None));
        }
        self.emit(Event::PeersChanged);
        let result = self.clone().connect_inner(id, addr, join).await;
        {
            let mut st = self.lock();
            st.connecting.remove(&key);
            if let Err(e) = &result {
                st.attempts.insert(key, (now_ms(), Some(e.to_string())));
            }
        }
        if let Err(e) = &result {
            let who = self.who(&id, &device);
            self.log(JournalKind::Failed { who, error: e.to_string() });
        }
        self.emit(Event::PeersChanged);
        result
    }

    pub(super) async fn connect_inner(
        self: Arc<Self>,
        id: PlaylistId,
        addr: EndpointAddr,
        join: Option<AclEntry>,
    ) -> Result<()> {
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.endpoint.connect(addr, ALPN))
            .await
            .map_err(|_| Error::Network("connection timed out".into()))?
            .map_err(|e| Error::Network(e.to_string()))?;
        let (mut send, mut recv) =
            conn.open_bi().await.map_err(|e| Error::Network(e.to_string()))?;
        write_frame(&mut send, &self.hello(&id, join)?).await?;
        let (vv, acl_ids) = match read_frame(&mut recv).await? {
            Frame::Welcome { addr, vv, acl_ids } => {
                self.learn(&id, [addr]);
                (vv, acl_ids)
            }
            Frame::Refuse { reason, acl } => {
                self.learn_removal(&id, acl);
                conn.close(0u32.into(), b"refused");
                return Err(Error::Forbidden(leak_reason(reason)));
            }
            Frame::Unknown => {
                conn.close(0u32.into(), b"incompatible");
                return Err(Error::Protocol(INCOMPATIBLE.into()));
            }
            _ => return Err(Error::Protocol("unexpected reply".into())),
        };
        let remote = conn.remote_id();
        let user = self
            .lock()
            .playlists
            .get(&id)
            .and_then(|e| e.pl.devices().into_iter().find(|(d, _)| *d == remote).map(|(_, u)| u))
            .unwrap_or(remote);
        let inner = self.clone();
        // The session lives in its own task; the connection is established.
        let ready = inner.start_session(id, conn, true, user, send, recv, vv, acl_ids)?;
        if let Some(ready) = ready {
            tokio::spawn(ready);
        }
        Ok(())
    }

    /// Host side: handshake of an incoming connection.
    pub(super) async fn accept(
        self: Arc<Self>,
        conn: Connection,
    ) -> Result<()> {
        if !self.online.load(Ordering::SeqCst) {
            conn.close(0u32.into(), b"offline");
            return Ok(());
        }
        let (mut send, mut recv) =
            conn.accept_bi().await.map_err(|e| Error::Network(e.to_string()))?;
        let Frame::Hello { playlist, cert, addr, join, vv, acl_ids } =
            read_frame(&mut recv).await?
        else {
            return Err(Error::Protocol(INCOMPATIBLE.into()));
        };
        let refuse = |reason: &str| Frame::Refuse { reason: reason.to_owned(), acl: Vec::new() };
        // QUIC proves the device key; the certificate attaches it to the user.
        if cert.device != conn.remote_id() || cert.verify().is_err() {
            write_frame(&mut send, &refuse("invalid device attestation")).await?;
            return Ok(());
        }
        let verdict = self.admit(&playlist, &cert, join.as_ref());
        match &verdict {
            Err(reason) => self.log(JournalKind::Refused { reason: (*reason).to_owned() }),
            Ok(_) if join.is_some() => {
                let title = self
                    .lock()
                    .playlists
                    .get(&playlist)
                    .map(|e| e.pl.view().title)
                    .unwrap_or_default();
                let who = match &join {
                    Some(AclEntry { body: AclBody::Join { pseudo, .. }, .. }) => {
                        pseudo.clone().unwrap_or_else(|| cert.user.fmt_short().to_string())
                    }
                    _ => String::new(),
                };
                self.log(JournalKind::Joined { who, playlist: title });
            }
            Ok(_) => {}
        }
        if verdict.is_ok() && addr.id == cert.device {
            self.learn(&playlist, [addr]);
        }
        let welcome = match verdict {
            Ok(w) => w,
            Err(reason) => {
                let acl = self
                    .lock()
                    .playlists
                    .get(&playlist)
                    .map(|e| e.pl.removal_proof(&cert.user))
                    .unwrap_or_default();
                write_frame(&mut send, &Frame::Refuse { reason: reason.to_owned(), acl }).await?;
                // Wait for the other side to hang up, or the reply could be cut short.
                let _ = tokio::time::timeout(CONNECT_TIMEOUT, conn.closed()).await;
                return Ok(());
            }
        };
        if let Some(j) = join {
            // Other peers learn of the arrival right away. The newcomer receives the
            // confirmation with the rest of what it is missing.
            let mut entries = vec![j];
            entries.extend(self.confirm_single_use(&playlist));
            self.broadcast(&playlist, Some(cert.device), Frame::Acl { entries });
            self.emit(Event::PlaylistChanged(playlist));
        }
        write_frame(&mut send, &welcome).await?;
        let session = self
            .clone()
            .start_session(playlist, conn, false, cert.user, send, recv, vv, acl_ids)?;
        if let Some(session) = session {
            session.await;
        }
        Ok(())
    }

    /// Decides whether to admit a device: admits its `Join` if any, then checks that its user
    /// is a member.
    pub(super) fn admit(
        &self,
        playlist: &PlaylistId,
        cert: &DeviceCert,
        join: Option<&AclEntry>,
    ) -> Result<Frame, &'static str> {
        let mut st = self.lock();
        let entry = st.playlists.get_mut(playlist).ok_or("unknown playlist")?;
        if let Some(j) = join {
            let AclBody::Join { user, capability, .. } = &j.body else {
                return Err("invalid join entry");
            };
            if *user != cert.user {
                return Err("invalid join entry");
            }
            // Expiry is judged here, once, at admission.
            if capability.is_expired(now_ms()) {
                return Err("invitation expired");
            }
            if entry.pl.spent_by_other(capability, user) {
                return Err("invitation already used");
            }
            // A member who gains nothing from a single-use link does not spend it.
            let spends_nothing = capability.capability.single_use
                && entry.pl.acl().role(user) >= Some(capability.capability.role);
            if !spends_nothing
                && entry.pl.ingest_acl([j.clone()]).map(|v| !v.is_empty()).unwrap_or(false) {
                self.save(entry);
            }
        }
        match entry.pl.acl().role(&cert.user) {
            Some(_) => Ok(Frame::Welcome {
                addr: self.endpoint.addr(),
                vv: entry.pl.version_vector(),
                acl_ids: entry.pl.acl_ids(),
            }),
            None => Err("not a member of this playlist"),
        }
    }

    /// Hangs up on removed members, after they were sent the news. If we are the one
    /// removed, closes every connection of the playlist.
    fn after_removals(
        &self,
        id: &PlaylistId,
        removed: &[PublicKey],
    ) {
        let me = self.identity.user();
        for user in removed {
            let is_removed =
                self.lock().playlists.get(id).is_some_and(|e| e.pl.is_removed(user));
            if !is_removed {
                continue;
            }
            if *user == me {
                self.lock().sessions.retain(|(p, _), s| {
                    let keep = p != id;
                    if !keep {
                        s.conn.close(0u32.into(), b"removed");
                    }
                    keep
                });
            } else {
                self.drop_sessions_of(id, user);
            }
        }
    }

    /// Names the arrivals through single-use links, if the playlist is ours.
    fn confirm_single_use(
        &self,
        id: &PlaylistId,
    ) -> Vec<AclEntry> {
        let mut st = self.lock();
        let Some(entry) = st.playlists.get_mut(id) else {
            return Vec::new();
        };
        let fresh = entry.pl.confirm_single_use().unwrap_or_default();
        if !fresh.is_empty() {
            self.save(entry);
        }
        fresh
    }

    /// Records what a host sent to show we were removed from a playlist.
    fn learn_removal(
        &self,
        id: &PlaylistId,
        acl: Vec<AclEntry>,
    ) {
        if acl.is_empty() {
            return;
        }
        {
            let mut st = self.lock();
            let Some(entry) = st.playlists.get_mut(id) else {
                return;
            };
            if entry.pl.ingest_acl(acl).map(|v| v.is_empty()).unwrap_or(true) {
                return;
            }
            self.save(entry);
        }
        self.emit(Event::PlaylistChanged(*id));
    }

    /// Ends the sessions of a playlist with a user's devices once what is queued for them
    /// has been sent: the connection itself is left for them to close.
    pub(super) fn drop_sessions_of(
        &self,
        id: &PlaylistId,
        user: &PublicKey,
    ) {
        self.lock().sessions.retain(|(p, _), s| p != id || s.user != *user);
    }

    /// Registers the session, sends what the other is missing, then returns the read loop (to
    /// await or to spawn in a task).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_session(
        self: Arc<Self>,
        id: PlaylistId,
        conn: Connection,
        dialed_by_me: bool,
        user: PublicKey,
        mut send: SendStream,
        mut recv: RecvStream,
        their_vv: BTreeMap<u64, i32>,
        their_acl: Vec<String>,
    ) -> Result<Option<impl std::future::Future<Output = ()> + Send + 'static>> {
        let device = conn.remote_id();
        let key = (id, device);
        let (tx, mut rx) = mpsc::unbounded_channel::<Frame>();
        // Two devices joining at the same time open two connections. Both sides keep the
        // same one: the one opened by the smaller key.
        let me_first = self.identity.device().as_bytes() < device.as_bytes();
        let preferred = dialed_by_me == me_first;
        {
            let mut st = self.lock();
            if let Some(existing) = st.sessions.get(&key) {
                let existing_preferred = existing.dialed_by_me == me_first;
                if existing_preferred && !preferred {
                    conn.close(0u32.into(), b"duplicate");
                    return Ok(None);
                }
            }
            let entry = st.playlists.get(&id).ok_or(Error::UnknownPlaylist)?;
            let theirs: HashSet<&String> = their_acl.iter().collect();
            let acl: Vec<AclEntry> =
                entry.pl.acl_entries().filter(|e| !theirs.contains(&e.id())).cloned().collect();
            let updates = entry.pl.missing_for(&their_vv);
            if !acl.is_empty() {
                let _ = tx.send(Frame::Acl { entries: acl });
            }
            for chunk in updates.chunks(UPDATES_PER_FRAME) {
                let _ = tx.send(Frame::Updates { updates: chunk.to_vec() });
            }
            let addrs: Vec<EndpointAddr> =
                entry.hints.iter().filter(|a| a.id != device).cloned().collect();
            if !addrs.is_empty() {
                let _ = tx.send(Frame::Peers { addrs });
            }
            let presence = self.my_presence.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let _ = tx.send(Frame::Presence { presence });
            if let Some(old) = st.sessions.insert(
                key,
                Session {
                    tx,
                    conn: conn.clone(),
                    user,
                    last_sync_ms: now_ms(),
                    dialed_by_me,
                },
            ) {
                old.conn.close(0u32.into(), b"replaced");
            }
            st.unsent.remove(&id);
            st.unsent_since.remove(&id);
        }
        self.emit(Event::PeersChanged);
        self.emit(Event::FriendsChanged);
        let relay = matches!(link_of(&conn).0, LinkKind::Relay);
        let who = self.who(&id, &device);
        self.log(JournalKind::Connected { who, relay });
        // Connected friend: offer them the "Friends" playlists.
        self.offer_friends_playlists(user);

        let writer = tokio::spawn(async move {
            while let Some(frame) = rx.recv().await {
                if write_frame(&mut send, &frame).await.is_err() {
                    break;
                }
            }
            let _ = send.finish();
        });

        let inner = self.clone();
        Ok(Some(async move {
            loop {
                let frame = match read_frame(&mut recv).await {
                    Ok(f) => f,
                    Err(_) => break,
                };
                inner.handle(id, device, frame);
            }
            writer.abort();
            let who = inner.who(&id, &device);
            inner.log(JournalKind::Disconnected { who });
            {
                let mut st = inner.lock();
                // Only remove our own session (not a newer one).
                if st.sessions.get(&key).is_some_and(|s| s.conn.stable_id() == conn.stable_id()) {
                    st.sessions.remove(&key);
                }
            }
            inner.emit(Event::PeersChanged);
        }))
    }

    /// Frame received from a peer: integrates it, records it, relays what was new.
    pub(super) fn handle(
        &self,
        id: PlaylistId,
        from: PublicKey,
        frame: Frame,
    ) {
        let relay = {
            let mut st = self.lock();
            let Some(entry) = st.playlists.get_mut(&id) else {
                return;
            };
            let mut devices = None;
            let relay = match frame {
                Frame::Acl { entries } => {
                    let fresh = entry.pl.ingest_acl(entries).unwrap_or_default();
                    if !fresh.is_empty() {
                        devices = Some(entry.pl.devices());
                    }
                    (!fresh.is_empty()).then_some(Frame::Acl { entries: fresh })
                }
                Frame::Updates { updates } => {
                    let fresh = entry.pl.ingest_updates(updates).unwrap_or_default();
                    (!fresh.is_empty()).then_some(Frame::Updates { updates: fresh })
                }
                Frame::Peers { addrs } => {
                    drop(st);
                    self.learn(&id, addrs);
                    return;
                }
                Frame::Presence { mut presence } => {
                    let Some(user) = st.sessions.get(&(id, from)).map(|s| s.user) else {
                        return;
                    };
                    // Photo too large: ignored (the rest of the presence still counts).
                    if presence
                        .avatar
                        .as_ref()
                        .is_some_and(|a| a.len() > crate::social::AVATAR_MAX_BYTES)
                    {
                        presence.avatar = None;
                    }
                    st.presence.insert(user, presence);
                    drop(st);
                    self.emit(Event::FriendsChanged);
                    return;
                }
                Frame::ListenInvite { invite } => {
                    let Some(user) = st.sessions.get(&(id, from)).map(|s| s.user) else {
                        return;
                    };
                    drop(st);
                    self.on_listen_invite(user, invite);
                    return;
                }
                Frame::Offer { invite } => {
                    // Only the capability's issuer can offer it: the friend who sends it.
                    let Some(sender) = st.sessions.get(&(id, from)).map(|s| s.user) else {
                        return;
                    };
                    let known = st.playlists.contains_key(&invite.playlist)
                        || st.offers.iter().any(|o| o.playlist == invite.playlist);
                    if known || !offer_acceptable(&invite, &sender, now_ms()) {
                        return;
                    }
                    if st.offers.len() >= MAX_PENDING {
                        st.offers.remove(0);
                    }
                    st.offers.push(invite.clone());
                    drop(st);
                    self.emit(Event::Offered(invite));
                    return;
                }
                _ => None,
            };
            if relay.is_some() {
                self.save(entry);
            }
            // A peer reached only through its link was known only by its device key: the
            // journal now gives its user.
            if let Some(devices) = devices {
                for ((p, device), s) in st.sessions.iter_mut() {
                    if *p == id
                        && let Some((_, user)) = devices.iter().find(|(d, _)| d == device)
                    {
                        s.user = *user;
                    }
                }
            }
            if let Some(s) = st.sessions.get_mut(&(id, from)) {
                s.last_sync_ms = now_ms();
            }
            relay
        };
        if let Some(frame) = relay {
            self.relay(id, from, frame);
        }
    }

    /// Passes on what a peer's frame taught us, and applies what follows from it.
    fn relay(
        &self,
        id: PlaylistId,
        from: PublicKey,
        frame: Frame,
    ) {
        let removed: Vec<PublicKey> = match &frame {
            Frame::Acl { entries } => entries
                .iter()
                .filter_map(|e| match &e.body {
                    AclBody::SetRole { user, role: None, .. } => Some(*user),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let acl_changed = matches!(frame, Frame::Acl { .. });
        self.broadcast(&id, Some(from), frame);
        if acl_changed {
            let entries = self.confirm_single_use(&id);
            if !entries.is_empty() {
                self.broadcast(&id, None, Frame::Acl { entries });
            }
        }
        self.after_removals(&id, &removed);
        self.emit(Event::PlaylistChanged(id));
    }
}
