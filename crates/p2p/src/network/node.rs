//! The iroh node: connections between devices, catch-up and broadcast.
//!
//! Protocol `mixtape/sync/1`, one bidirectional stream per playlist and per peer, made of
//! frames `length (u32) + JSON`:
//!
//! 1. The client sends `Hello`: the playlist, its device certificate, its version vector,
//!    the IDs of the journal entries it has and, if it is joining, its `Join` entry.
//! 2. The host checks that the client's QUIC key is indeed the certified device, admits the
//!    `Join` if the capability is valid **and not expired**, then refuses any device whose
//!    user is not a member. It replies `Welcome` with its own version vector.
//! 3. Each side sends what the other is missing: journal entries, then signed updates beyond
//!    the other's vector. This is offline catch-up: it depends on no third peer.
//! 4. The stream stays open: each new update, local or received from another peer, is
//!    relayed to all connected peers of the playlist.
//!
//! Every peer that has the playlist serves the others, not only the invitation's host: if the
//! owner is offline, online friends keep syncing among themselves.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::address_lookup::MemoryLookup;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{Endpoint, EndpointAddr, PublicKey, Watcher};
use iroh_gossip::Gossip;
use mixtape_core::TrackRef;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc};

use super::config::NetworkConfigExt;
use crate::acl::{AclBody, AclEntry, PlaylistId, Role};
use crate::config::{NetworkConfig, RelayChoice};
use crate::invite::Invite;
use crate::keys::{DeviceCert, Identity};
use crate::listen::{Command, ListenInvite};
use crate::playlist::{PlaylistView, SharedPlaylist};
use crate::session::ListenState;
use crate::social::{Presence, SocialLog};
use crate::store::Store;
use crate::update::SignedUpdate;
use crate::{Error, LinkKind, Result, now_ms};

pub const ALPN: &[u8] = b"mixtape/sync/1";
const MAX_FRAME: usize = 16 * 1024 * 1024;
const RETRY_AFTER_MS: u64 = 15_000;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

// Passing frames, serialized right away: their in-memory size does not matter much.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Frame {
    Hello {
        playlist: PlaylistId,
        cert: DeviceCert,
        addr: EndpointAddr,
        join: Option<AclEntry>,
        vv: BTreeMap<u64, i32>,
        acl_ids: Vec<String>,
    },
    Welcome {
        addr: EndpointAddr,
        vv: BTreeMap<u64, i32>,
        acl_ids: Vec<String>,
    },
    Refuse {
        reason: String,
    },
    Acl {
        entries: Vec<AclEntry>,
    },
    Updates {
        updates: Vec<SignedUpdate>,
    },
    /// Addresses known to the other devices of the playlist: a friend can thus reach another
    /// friend without going through the host or the directory.
    Peers {
        addrs: Vec<EndpointAddr>,
    },
    /// What the device listens to and its services (friend card).
    Presence {
        presence: Presence,
    },
    /// Direct invitation to a synchronized listening session.
    ListenInvite {
        invite: ListenInvite,
    },
    /// Direct invitation to a playlist (invited friend, or the "Friends" playlist).
    Offer {
        invite: Invite,
    },
}

/// A line of the network journal (Diagnostic screen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub at_ms: u64,
    pub kind: JournalKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalKind {
    Connected {
        who: String,
        relay: bool,
    },
    Disconnected {
        who: String,
    },
    Failed {
        who: String,
        error: String,
    },
    Refused {
        reason: String,
    },
    Joined {
        who: String,
        playlist: String,
    },
    Online(bool),
    /// Local error (disk write, unreadable message).
    Error {
        message: String,
    },
}

const JOURNAL_MAX: usize = 200;
/// Received invitations kept pending (the oldest are dropped).
pub(crate) const MAX_PENDING: usize = 32;
/// Addresses kept per playlist.
const MAX_HINTS: usize = 64;
/// Updates per frame: a long history is sent in several frames.
const UPDATES_PER_FRAME: usize = 256;

/// What changes, to refresh the UI.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    PlaylistsChanged,
    PlaylistChanged(PlaylistId),
    PeersChanged,
    OnlineChanged(bool),
    FriendsChanged,
    /// Listening session: participants, state, votes.
    ListenChanged,
    /// A friend invites us to listen.
    ListenInvited(ListenInvite),
    /// A guest's command, to be executed by the host on its player.
    ListenCommand {
        from: PublicKey,
        pseudo: Option<String>,
        cmd: Command,
    },
    /// The guest must re-sync (new track, play or pause, host's request).
    ListenResync,
    ListenEnded,
    /// A friend offers a playlist.
    Offered(Invite),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerStatus {
    pub device: PublicKey,
    pub user: PublicKey,
    pub pseudo: Option<String>,
    pub playlist: PlaylistId,
    pub playlist_title: String,
    pub link: LinkKind,
    pub rtt_ms: Option<u32>,
    pub last_sync_ms: Option<u64>,
    pub last_error: Option<String>,
}

/// Network diagnostics: what is needed to understand why two devices do not see each other.
#[derive(Debug, Clone, PartialEq)]
pub struct NetDiagnostics {
    pub device: PublicKey,
    pub user: PublicKey,
    pub online: bool,
    pub relay: RelayChoice,
    pub dns_host: Option<String>,
    /// Home relay and state of the connection to that relay.
    pub home_relays: Vec<(String, bool)>,
    pub direct_addrs: Vec<SocketAddr>,
    pub bound_sockets: Vec<SocketAddr>,
    pub peers: Vec<PeerStatus>,
}

pub(crate) struct Session {
    tx: mpsc::UnboundedSender<Frame>,
    pub(crate) conn: Connection,
    pub(crate) user: PublicKey,
    last_sync_ms: u64,
    /// Who opened the connection: used to break a tie between two crossed connections.
    dialed_by_me: bool,
}

pub(crate) struct Entry {
    pub(crate) pl: SharedPlaylist,
    hints: Vec<EndpointAddr>,
}

#[derive(Default)]
pub(crate) struct State {
    pub(crate) playlists: HashMap<PlaylistId, Entry>,
    pub(crate) sessions: HashMap<(PlaylistId, PublicKey), Session>,
    connecting: HashSet<(PlaylistId, PublicKey)>,
    /// Last attempt and last error, per (playlist, device).
    attempts: HashMap<(PlaylistId, PublicKey), (u64, Option<String>)>,
    pub(crate) listen: Option<ListenState>,
    pub(crate) listen_invites: Vec<ListenInvite>,
    /// Last announced presence, per user.
    pub(crate) presence: HashMap<PublicKey, Presence>,
    pub(crate) social: SocialLog,
    /// Direct invitations received, not yet handled.
    pub(crate) offers: Vec<Invite>,
    /// "Friends" playlists already offered: (playlist, user).
    offered: HashSet<(PlaylistId, [u8; 32])>,
    /// Links issued: (playlist, issued at, expires at).
    issued: Vec<(PlaylistId, u64, u64)>,
    journal: std::collections::VecDeque<JournalEntry>,
    /// Local edits made with no connected peer for their playlist, with the time of the first.
    unsent: HashMap<PlaylistId, u32>,
    unsent_since: HashMap<PlaylistId, u64>,
}

pub(crate) struct Inner {
    pub(crate) identity: Identity,
    pub(crate) pseudo: Option<String>,
    config: NetworkConfig,
    pub(crate) endpoint: Endpoint,
    store: Option<Store>,
    state: Mutex<State>,
    events: broadcast::Sender<Event>,
    online: AtomicBool,
    pub(crate) gossip: Gossip,
    /// Addresses learned (links, peers): gossip only knows keys.
    memory: MemoryLookup,
    pub(crate) my_presence: Mutex<Presence>,
}

impl std::fmt::Debug for Inner {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Node").field("identity", &self.identity).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
struct SyncProtocol(Arc<Inner>);

/// A device's sharing node. Cloneable; all methods are asynchronous and must run in a tokio
/// runtime.
#[derive(Debug, Clone)]
pub struct Node {
    pub(crate) inner: Arc<Inner>,
    router: Arc<Router>,
}

impl Node {
    /// Starts the node: binds the iroh endpoint, loads the playlists from disk and starts the
    /// peer connection loop.
    pub async fn spawn(
        identity: Identity,
        pseudo: Option<String>,
        config: NetworkConfig,
        store: Option<Store>,
    ) -> Result<Self> {
        let endpoint = config
            .builder()?
            .secret_key(identity.device_secret().clone())
            .alpns(vec![ALPN.to_vec(), iroh_gossip::ALPN.to_vec()])
            .bind()
            .await
            .map_err(|e| Error::Network(e.to_string()))?;
        let memory = MemoryLookup::new();
        if let Ok(lookup) = endpoint.address_lookup() {
            lookup.add(memory.clone());
        }
        let mut state = State::default();
        let mut corrupt = Vec::new();
        if let Some(store) = &store {
            let (loaded, bad) = store.load_all(&identity);
            corrupt = bad;
            for (pl, hints) in loaded {
                for h in &hints {
                    memory.add_endpoint_info(h.clone());
                }
                state.playlists.insert(*pl.id(), Entry { pl, hints });
            }
            state.social = store.load_social();
        }
        let gossip = Gossip::builder().spawn(endpoint.clone());
        let (events, _) = broadcast::channel(256);
        let my_presence = Mutex::new(Presence { pseudo: pseudo.clone(), ..Presence::default() });
        let inner = Arc::new(Inner {
            identity,
            pseudo,
            config,
            endpoint: endpoint.clone(),
            store,
            state: Mutex::new(state),
            events,
            online: AtomicBool::new(true),
            gossip: gossip.clone(),
            memory,
            my_presence,
        });
        let router = Router::builder(endpoint)
            .accept(ALPN, SyncProtocol(inner.clone()))
            .accept(iroh_gossip::ALPN, gossip)
            .spawn();
        let node = Self { inner, router: Arc::new(router) };
        for file in corrupt {
            node.inner.log(JournalKind::Error {
                message: format!("local copy unreadable, set aside: {file}"),
            });
        }
        node.spawn_connect_loop();
        Ok(node)
    }

    pub fn identity(&self) -> &Identity {
        &self.inner.identity
    }

    /// Full address of this device (key, relay, direct addresses).
    pub fn addr(&self) -> EndpointAddr {
        self.inner.endpoint.addr()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    pub async fn shutdown(&self) {
        self.leave_listening();
        let _ = self.router.shutdown().await;
    }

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
    fn commit_acl(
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
    fn publish_acl(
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

    /// Joins a playlist from a link: connects to the host, presents the capability, downloads
    /// the document and stays subscribed.
    pub async fn join(
        &self,
        link: &str,
    ) -> Result<PlaylistId> {
        let invite = Invite::parse(link)?;
        if invite.is_expired(now_ms()) {
            return Err(Error::InviteExpired);
        }
        if !self.is_online() {
            return Err(Error::Network("offline".into()));
        }
        let id = invite.playlist;
        let join = SharedPlaylist::join_entry(
            &self.inner.identity,
            invite.capability.clone(),
            self.inner.pseudo.clone(),
        );
        let inserted = {
            let mut st = self.inner.lock();
            if let std::collections::hash_map::Entry::Vacant(slot) = st.playlists.entry(id) {
                let pl = SharedPlaylist::from_parts(
                    id,
                    self.inner.identity.clone(),
                    [join.clone()],
                    [],
                )?;
                slot.insert(Entry { pl, hints: vec![invite.host.clone()] });
                true
            } else {
                false
            }
        };
        let host = invite.host.clone();
        if let Err(e) = self.inner.clone().connect(id, host, Some(join)).await {
            // No ghost copy if the host refused; an existing copy stays.
            if inserted {
                self.inner.lock().playlists.remove(&id);
            }
            return Err(e);
        }
        {
            let st = self.inner.lock();
            if let Some(e) = st.playlists.get(&id) {
                self.inner.save(e);
            }
        }
        self.inner.emit(Event::PlaylistsChanged);
        Ok(id)
    }

    /// Local edits not yet sent to a peer (lost connection).
    pub fn unsent_edits(&self) -> u32 {
        self.inner.lock().unsent.values().sum()
    }

    /// Number of connected devices, across all playlists.
    pub fn connected_devices(&self) -> usize {
        let st = self.inner.lock();
        st.sessions.keys().map(|(_, d)| *d.as_bytes()).collect::<HashSet<_>>().len()
    }

    pub fn is_online(&self) -> bool {
        self.inner.online.load(Ordering::SeqCst)
    }

    /// Goes offline (closes all connections and refuses incoming ones) or back online (and
    /// restarts the catch-up at once).
    pub async fn set_online(
        &self,
        online: bool,
    ) {
        self.inner.online.store(online, Ordering::SeqCst);
        self.inner.log(JournalKind::Online(online));
        if !online {
            let sessions: Vec<Session> = {
                let mut st = self.inner.lock();
                st.attempts.clear();
                st.sessions.drain().map(|(_, s)| s).collect()
            };
            for s in sessions {
                s.conn.close(0u32.into(), b"offline");
            }
            self.inner.emit(Event::PeersChanged);
        } else {
            self.inner.lock().attempts.clear();
            self.sync_now().await;
        }
        self.inner.emit(Event::OnlineChanged(online));
    }

    /// Immediately tries to reach each known device without an open connection, and waits
    /// for the handshakes to end.
    pub async fn sync_now(&self) {
        let targets = self.inner.targets(true);
        let mut tasks = Vec::new();
        for (id, addr) in targets {
            let inner = self.inner.clone();
            tasks.push(tokio::spawn(async move {
                let _ = inner.connect(id, addr, None).await;
            }));
        }
        for t in tasks {
            let _ = t.await;
        }
    }

    pub fn diagnostics(&self) -> NetDiagnostics {
        let ep = &self.inner.endpoint;
        let addr = ep.addr();
        let home_relays = ep
            .home_relay_status()
            .get()
            .iter()
            .map(|r| (r.url().to_string(), r.is_connected()))
            .collect();
        let st = self.inner.lock();
        let mut peers = Vec::new();
        for (id, entry) in &st.playlists {
            let view_title = entry.pl.view().title;
            for (device, user) in entry.pl.devices() {
                if device == self.inner.identity.device() {
                    continue;
                }
                let key = (*id, device);
                let (link, rtt_ms, last_sync_ms) = match st.sessions.get(&key) {
                    Some(s) => {
                        let (kind, rtt) = link_of(&s.conn);
                        (kind, rtt, Some(s.last_sync_ms))
                    }
                    None if st.connecting.contains(&key) => (LinkKind::Connecting, None, None),
                    None => (LinkKind::Offline, None, None),
                };
                peers.push(PeerStatus {
                    device,
                    user,
                    pseudo: entry.pl.pseudo_of(&user),
                    playlist: *id,
                    playlist_title: view_title.clone(),
                    link,
                    rtt_ms,
                    last_sync_ms,
                    last_error: st.attempts.get(&key).and_then(|(_, e)| e.clone()),
                });
            }
        }
        peers.sort_by(|a, b| a.playlist_title.cmp(&b.playlist_title).then(a.pseudo.cmp(&b.pseudo)));
        NetDiagnostics {
            device: self.inner.identity.device(),
            user: self.inner.identity.user(),
            online: self.is_online(),
            relay: self.inner.config.relay.clone(),
            dns_host: self.inner.config.dns.host().map(str::to_owned),
            home_relays,
            direct_addrs: addr.ip_addrs().copied().collect(),
            bound_sockets: ep.bound_sockets(),
            peers,
        }
    }

    fn spawn_connect_loop(&self) {
        let inner = Arc::downgrade(&self.inner);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            loop {
                tick.tick().await;
                let Some(inner) = inner.upgrade() else { break };
                if inner.endpoint.is_closed() {
                    break;
                }
                for (id, addr) in inner.targets(false) {
                    let inner = inner.clone();
                    tokio::spawn(async move {
                        let _ = inner.connect(id, addr, None).await;
                    });
                }
            }
        });
    }
}

pub(crate) fn link_of(conn: &Connection) -> (LinkKind, Option<u32>) {
    let paths = conn.paths();
    let selected = paths.iter().find(|p| p.is_selected());
    match selected {
        Some(p) if p.is_relay() => (LinkKind::Relay, Some(p.rtt().as_millis() as u32)),
        Some(p) => (LinkKind::Direct, Some(p.rtt().as_millis() as u32)),
        None => (LinkKind::Connecting, None),
    }
}

impl Inner {
    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        // A panic elsewhere must not make the node unusable.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn emit(
        &self,
        e: Event,
    ) {
        let _ = self.events.send(e);
    }

    pub(crate) fn log(
        &self,
        kind: JournalKind,
    ) {
        let mut st = self.lock();
        if st.journal.len() >= JOURNAL_MAX {
            st.journal.pop_front();
        }
        st.journal.push_back(JournalEntry { at_ms: now_ms(), kind });
    }

    /// Name to show for a playlist's device.
    fn who(
        &self,
        id: &PlaylistId,
        device: &PublicKey,
    ) -> String {
        let st = self.lock();
        st.playlists
            .get(id)
            .and_then(|e| {
                let user = e.pl.devices().into_iter().find(|(d, _)| d == device)?.1;
                e.pl.pseudo_of(&user)
            })
            .unwrap_or_else(|| device.fmt_short().to_string())
    }

    /// Offers this friend the "Friends" playlists we own.
    fn offer_friends_playlists(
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

    pub(crate) fn save_social(
        &self,
        log: &SocialLog,
    ) {
        if let Some(store) = &self.store
            && let Err(e) = store.save_social(log)
        {
            self.log(JournalKind::Error { message: e.to_string() });
        }
    }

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
    fn send_where(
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

    fn save(
        &self,
        entry: &Entry,
    ) {
        if let Some(store) = &self.store {
            // A failed write must not break the session: the in-memory copy stays right, and
            // the next write will retry.
            if let Err(e) = store.save(&entry.pl, &entry.hints) {
                self.log(JournalKind::Error { message: e.to_string() });
            }
        }
    }

    /// Remembers the playlist's device addresses (except ours) and forwards the new ones to
    /// connected peers.
    fn learn(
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
    fn targets(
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
    fn broadcast(
        &self,
        id: &PlaylistId,
        except: Option<PublicKey>,
        frame: Frame,
    ) {
        self.send_where(|(p, device), _| p == id && Some(*device) != except, frame);
    }

    fn hello(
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
    async fn connect(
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

    async fn connect_inner(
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
            Frame::Refuse { reason } => {
                conn.close(0u32.into(), b"refused");
                return Err(Error::Forbidden(leak_reason(reason)));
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
    async fn accept(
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
            return Err(Error::Protocol("Hello expected".into()));
        };
        let refuse = |reason: &str| Frame::Refuse { reason: reason.to_owned() };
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
                write_frame(&mut send, &refuse(reason)).await?;
                return Ok(());
            }
        };
        if let Some(j) = join {
            // Other peers learn of the arrival right away.
            self.broadcast(&playlist, Some(cert.device), Frame::Acl { entries: vec![j] });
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
    fn admit(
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
            if entry.pl.ingest_acl([j.clone()]).map(|v| !v.is_empty()).unwrap_or(false) {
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

    /// Registers the session, sends what the other is missing, then returns the read loop (to
    /// await or to spawn in a task).
    #[allow(clippy::too_many_arguments)]
    fn start_session(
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
    fn handle(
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
            self.broadcast(&id, Some(from), frame);
            self.emit(Event::PlaylistChanged(id));
        }
    }
}

impl ProtocolHandler for SyncProtocol {
    async fn accept(
        &self,
        conn: Connection,
    ) -> Result<(), AcceptError> {
        self.0.clone().accept(conn).await.map_err(AcceptError::from_err)
    }
}

/// An offer received from a friend is valid if they signed the capability, it is intact and
/// not expired.
pub(crate) fn offer_acceptable(
    invite: &Invite,
    sender: &PublicKey,
    now: u64,
) -> bool {
    &invite.capability.capability.issuer == sender
        && invite.capability.verify(&invite.playlist).is_ok()
        && !invite.is_expired(now)
}

fn leak_reason(reason: String) -> &'static str {
    // Refusal reasons are few and short; we avoid lengthening the error enum for text coming
    // from the peer. The match keys are wire values sent by peers, so they must match what the host sends.
    match reason.as_str() {
        "invitation expired" => "invitation expired",
        "not a member of this playlist" => "not a member of this playlist",
        "unknown playlist" => "unknown playlist at the host",
        _ => "refused by the host",
    }
}

async fn write_frame(
    send: &mut SendStream,
    frame: &Frame,
) -> Result<()> {
    let bytes = serde_json::to_vec(frame)?;
    if bytes.len() > MAX_FRAME {
        return Err(Error::Protocol("frame too large".into()));
    }
    send.write_all(&(bytes.len() as u32).to_be_bytes())
        .await
        .map_err(|e| Error::Network(e.to_string()))?;
    send.write_all(&bytes).await.map_err(|e| Error::Network(e.to_string()))?;
    Ok(())
}

async fn read_frame(recv: &mut RecvStream) -> Result<Frame> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.map_err(|e| Error::Network(e.to_string()))?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(Error::Protocol("frame too large".into()));
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await.map_err(|e| Error::Network(e.to_string()))?;
    Ok(serde_json::from_slice(&buf)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acl::SignedCapability;
    use iroh::SecretKey;

    fn invite(
        issuer: &SecretKey,
        owner: &SecretKey,
        expires: u64,
    ) -> Invite {
        let id = PlaylistId::new(owner.public());
        Invite {
            playlist: id,
            title: "x".into(),
            inviter: None,
            track_count: 0,
            host: EndpointAddr::new(SecretKey::generate().public()),
            capability: SignedCapability::issue(issuer, id, Role::Editor, expires, true).unwrap(),
        }
    }

    #[test]
    fn offers_must_come_from_their_issuer() {
        let owner = SecretKey::generate();
        let mallory = SecretKey::generate();
        let ok = invite(&owner, &owner, u64::MAX);
        assert!(offer_acceptable(&ok, &owner.public(), 0));
        // Relayed by someone other than the issuer: refused.
        assert!(!offer_acceptable(&ok, &mallory.public(), 0));
        // Expired: refused.
        assert!(!offer_acceptable(&invite(&owner, &owner, 10), &owner.public(), 20));
        // Tampered capability: refused.
        let mut forged = ok.clone();
        forged.capability.capability.role = Role::Reader;
        assert!(!offer_acceptable(&forged, &owner.public(), 0));
    }
}
