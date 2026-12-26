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
use super::directory::Directory;
use super::own_devices::{self, Own};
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

mod connection;
mod invites;
mod playlist_api;
mod routing;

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
        /// For a removed member: the owner's entries proving it.
        #[serde(default)]
        acl: Vec<AclEntry>,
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
    /// A frame this build cannot decode (sent by a build with another protocol): skipped
    /// instead of tearing the connection down. Never sent.
    #[serde(skip)]
    Unknown,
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
    pub(super) hints: Vec<EndpointAddr>,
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
    /// Name shown to friends. It can change while the node runs.
    pseudo: Mutex<Option<String>>,
    config: NetworkConfig,
    /// Where short links are kept.
    pub(super) directory: Mutex<Option<Directory>>,
    pub(crate) endpoint: Endpoint,
    pub(super) store: Option<Store>,
    state: Mutex<State>,
    events: broadcast::Sender<Event>,
    online: AtomicBool,
    pub(crate) gossip: Gossip,
    /// Addresses learned (links, peers): gossip only knows keys.
    memory: MemoryLookup,
    pub(crate) my_presence: Mutex<Presence>,
    pub(super) own: Own,
}

impl Inner {
    pub(crate) fn pseudo(&self) -> Option<String> {
        self.pseudo.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn set_pseudo(
        &self,
        pseudo: Option<String>,
    ) {
        *self.pseudo.lock().unwrap_or_else(|e| e.into_inner()) = pseudo;
    }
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

#[derive(Debug, Clone)]
struct OwnProtocol(Arc<Inner>);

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
            .alpns(vec![ALPN.to_vec(), own_devices::ALPN.to_vec(), iroh_gossip::ALPN.to_vec()])
            .bind()
            .await
            .map_err(|e| Error::Network(e.to_string()))?;
        let memory = MemoryLookup::new();
        if let Ok(lookup) = endpoint.address_lookup() {
            lookup.add(memory.clone());
        }
        let mut state = State::default();
        let mut corrupt = Vec::new();
        let own = Own::new(store.as_ref().map(Store::load_own_devices).unwrap_or_default());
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
        let my_presence = Mutex::new(Presence {
            pseudo: pseudo.clone(),
            proto: crate::PROTOCOL_VERSION,
            app_version: crate::APP_VERSION.to_owned(),
            ..Presence::default()
        });
        let inner = Arc::new(Inner {
            identity,
            pseudo: Mutex::new(pseudo),
            directory: Mutex::new(Directory::of(&config)),
            config,
            endpoint: endpoint.clone(),
            store,
            state: Mutex::new(state),
            events,
            online: AtomicBool::new(true),
            gossip: gossip.clone(),
            memory,
            my_presence,
            own,
        });
        let router = Router::builder(endpoint)
            .accept(ALPN, SyncProtocol(inner.clone()))
            .accept(own_devices::ALPN, OwnProtocol(inner.clone()))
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

    /// Joins a playlist from a link: connects to the host, presents the capability, downloads
    /// the document and stays subscribed.
    pub async fn join(
        &self,
        link: &str,
    ) -> Result<PlaylistId> {
        let invite = Invite::parse(&self.full_link(crate::invite::SCHEME, link).await?)?;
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
            self.inner.pseudo(),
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
        self.inner.is_up()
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

    pub(super) fn is_up(&self) -> bool {
        self.online.load(Ordering::SeqCst)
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
}

impl ProtocolHandler for SyncProtocol {
    async fn accept(
        &self,
        conn: Connection,
    ) -> Result<(), AcceptError> {
        self.0.clone().accept(conn).await.map_err(AcceptError::from_err)
    }
}

impl ProtocolHandler for OwnProtocol {
    async fn accept(
        &self,
        conn: Connection,
    ) -> Result<(), AcceptError> {
        self.0.clone().accept_own(conn).await.map_err(AcceptError::from_err)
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
        "invitation already used" => "invitation already used",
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
    // A frame we do not understand (new variant, changed field) says the other side runs
    // another version: the caller decides, the stream itself stays in sync.
    Ok(serde_json::from_slice(&buf).unwrap_or(Frame::Unknown))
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
    fn a_refusal_from_an_older_build_is_still_read() {
        let old = r#"{"refuse":{"reason":"invitation expired"}}"#;
        let frame: Frame = serde_json::from_str(old).unwrap();
        assert!(
            matches!(frame, Frame::Refuse { reason, acl } if reason == "invitation expired" && acl.is_empty())
        );
    }

    #[test]
    fn a_frame_from_a_newer_build_is_not_mistaken_for_another() {
        assert!(serde_json::from_str::<Frame>(r#"{"brand_new":{}}"#).is_err());
    }

    #[test]
    fn only_known_refusal_reasons_are_repeated() {
        for known in
            ["invitation expired", "invitation already used", "not a member of this playlist"]
        {
            assert_eq!(leak_reason(known.to_owned()), known);
        }
        assert_eq!(leak_reason("<script>".to_owned()), "refused by the host");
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
