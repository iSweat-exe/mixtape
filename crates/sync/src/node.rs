//! Le nœud iroh : connexions entre appareils, rattrapage et diffusion.
//!
//! Protocole `mixtape/sync/1`, un flux bidirectionnel par playlist et par pair,
//! en trames `longueur (u32) + JSON` :
//!
//! 1. Le client envoie `Hello` : la playlist, son attestation d'appareil, son
//!    vecteur de version, les identifiants des entrées du journal qu'il a, et,
//!    s'il rejoint, son entrée `Join`.
//! 2. L'hôte vérifie que la clé QUIC du client est bien l'appareil attesté,
//!    accueille le `Join` si la capacité est valide **et non expirée**, puis
//!    refuse tout appareil dont l'utilisateur n'est pas membre. Il répond
//!    `Welcome` avec son propre vecteur de version.
//! 3. Chacun envoie ce qui manque à l'autre : entrées du journal, puis mises à
//!    jour signées au-delà du vecteur de l'autre. C'est le rattrapage hors
//!    ligne : il ne dépend d'aucun pair tiers.
//! 4. Le flux reste ouvert : chaque nouvelle mise à jour, locale ou reçue d'un
//!    autre pair, est relayée à tous les pairs connectés de la playlist.
//!
//! Tout pair qui a la playlist sert les autres, pas seulement l'hôte de
//! l'invitation : si le propriétaire est hors ligne, les amis en ligne
//! continuent de se synchroniser entre eux.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::address_lookup::MemoryLookup;
use iroh::{Endpoint, EndpointAddr, PublicKey, Watcher};
use iroh_gossip::Gossip;
use mixtape_core::TrackRef;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc};

use crate::acl::{AclBody, AclEntry, PlaylistId, Role};
use crate::config::{NetworkConfig, RelayChoice};
use crate::invite::Invite;
use crate::keys::{DeviceCert, Identity};
use crate::listen::{Command, ListenInvite};
use crate::session::ListenState;
use crate::social::{Presence, SocialLog};
use crate::playlist::{PlaylistView, SharedPlaylist};
use crate::store::Store;
use crate::update::SignedUpdate;
use crate::{Error, Result, now_ms};

pub const ALPN: &[u8] = b"mixtape/sync/1";
const MAX_FRAME: usize = 16 * 1024 * 1024;
const RETRY_AFTER_MS: u64 = 15_000;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

// Trames de passage, sérialisées aussitôt : la taille en mémoire importe peu.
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
    /// Adresses connues des autres appareils de la playlist : un ami peut ainsi
    /// joindre un autre ami sans passer par l'hôte, ni par l'annuaire.
    Peers {
        addrs: Vec<EndpointAddr>,
    },
    /// Ce que l'appareil écoute et ses services (fiche ami).
    Presence {
        presence: Presence,
    },
    /// Invitation directe à une écoute synchronisée.
    ListenInvite {
        invite: ListenInvite,
    },
}

/// Ce qui change, pour rafraîchir l'interface.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    PlaylistsChanged,
    PlaylistChanged(PlaylistId),
    PeersChanged,
    OnlineChanged(bool),
    FriendsChanged,
    /// Session d'écoute : participants, état, votes.
    ListenChanged,
    /// Un ami nous invite à écouter.
    ListenInvited(ListenInvite),
    /// Commande d'un invité, à exécuter par l'hôte sur son lecteur.
    ListenCommand {
        from: PublicKey,
        pseudo: Option<String>,
        cmd: Command,
    },
    /// L'invité doit se recaler (nouvelle piste, lecture ou pause, demande de l'hôte).
    ListenResync,
    ListenEnded,
}

/// Comment on joint un pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// Connexion directe (hole punching réussi ou réseau local).
    Direct,
    /// Par un relais.
    Relay,
    /// Connexion en cours d'établissement.
    Connecting,
    /// Pas joignable pour l'instant.
    Offline,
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

/// Diagnostic réseau : de quoi comprendre pourquoi deux appareils ne se voient pas.
#[derive(Debug, Clone, PartialEq)]
pub struct NetDiagnostics {
    pub device: PublicKey,
    pub user: PublicKey,
    pub online: bool,
    pub relay: RelayChoice,
    pub dns_host: Option<String>,
    /// Relais de rattachement et état de la connexion à ce relais.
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
    /// Qui a ouvert la connexion : sert à départager deux connexions croisées.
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
    /// Dernière tentative et dernière erreur, par (playlist, appareil).
    attempts: HashMap<(PlaylistId, PublicKey), (u64, Option<String>)>,
    pub(crate) listen: Option<ListenState>,
    pub(crate) listen_invites: Vec<ListenInvite>,
    /// Dernière présence annoncée, par utilisateur.
    pub(crate) presence: HashMap<PublicKey, Presence>,
    pub(crate) social: SocialLog,
    /// Éditions locales faites sans aucun pair connecté pour leur playlist,
    /// avec l'heure de la première.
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
    /// Adresses apprises (liens, pairs) : gossip ne connaît que des clés.
    memory: MemoryLookup,
    pub(crate) my_presence: Mutex<Presence>,
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Node")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
struct SyncProtocol(Arc<Inner>);

/// Le nœud de partage d'un appareil. Clonable ; toutes les méthodes sont
/// asynchrones et doivent tourner dans un runtime tokio.
#[derive(Debug, Clone)]
pub struct Node {
    pub(crate) inner: Arc<Inner>,
    router: Arc<Router>,
}

impl Node {
    /// Démarre le nœud : lie le point d'accès iroh, charge les playlists du
    /// disque et lance la boucle de connexion aux pairs.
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
        if let Some(store) = &store {
            for (pl, hints) in store.load_all(&identity) {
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
            ..Presence::default()
        });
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
        let node = Self {
            inner,
            router: Arc::new(router),
        };
        node.spawn_connect_loop();
        Ok(node)
    }

    pub fn identity(&self) -> &Identity {
        &self.inner.identity
    }

    /// Adresse complète de cet appareil (clé, relais, adresses directes).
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

    // ── Playlists ──────────────────────────────────────────────────────────

    pub fn playlists(&self) -> Vec<PlaylistView> {
        let st = self.inner.lock();
        let mut out: Vec<PlaylistView> = st.playlists.values().map(|e| e.pl.view()).collect();
        out.sort_by(|a, b| {
            a.created_at_ms
                .cmp(&b.created_at_ms)
                .then(a.title.cmp(&b.title))
        });
        out
    }

    pub fn playlist(&self, id: &PlaylistId) -> Option<PlaylistView> {
        self.inner.lock().playlists.get(id).map(|e| e.pl.view())
    }

    /// Valeur brute du document (tests de convergence).
    pub fn deep_value(&self, id: &PlaylistId) -> Option<loro::LoroValue> {
        self.inner
            .lock()
            .playlists
            .get(id)
            .map(|e| e.pl.deep_value())
    }

    pub fn create_playlist(&self, title: &str) -> Result<PlaylistId> {
        let (pl, _, _) = SharedPlaylist::create(
            self.inner.identity.clone(),
            title,
            self.inner.pseudo.clone(),
        )?;
        let id = *pl.id();
        let entry = Entry {
            pl,
            hints: Vec::new(),
        };
        self.inner.save(&entry);
        self.inner.lock().playlists.insert(id, entry);
        self.inner.emit(Event::PlaylistsChanged);
        Ok(id)
    }

    /// Quitte une playlist : retire la copie locale et coupe les connexions.
    pub fn leave(&self, id: &PlaylistId) -> Result<()> {
        let mut st = self.inner.lock();
        st.playlists.remove(id);
        let keys: Vec<_> = st
            .sessions
            .keys()
            .filter(|(p, _)| p == id)
            .copied()
            .collect();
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
        self.inner.broadcast(
            id,
            None,
            Frame::Updates {
                updates: vec![update],
            },
        );
        self.inner.emit(Event::PlaylistChanged(*id));
        Ok(())
    }

    /// Playlist créée par un import : origine notée, pistes ajoutées d'un bloc.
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

    pub fn push_tracks(&self, id: &PlaylistId, tracks: &[(TrackRef, Option<String>)]) -> Result<()> {
        self.edit(id, |pl| pl.push_tracks(tracks))
    }

    /// Heure de la première édition pas encore envoyée de cette playlist.
    pub fn unsent_since(&self, id: &PlaylistId) -> Option<u64> {
        self.inner.lock().unsent_since.get(id).copied()
    }

    pub fn push_track(&self, id: &PlaylistId, track: &TrackRef) -> Result<()> {
        self.edit(id, |pl| pl.push_track(track))
    }

    pub fn insert_track(&self, id: &PlaylistId, pos: usize, track: &TrackRef) -> Result<()> {
        self.edit(id, |pl| pl.insert_track(pos, track))
    }

    pub fn remove_track(&self, id: &PlaylistId, pos: usize) -> Result<()> {
        self.edit(id, |pl| pl.remove_track(pos))
    }

    pub fn move_track(&self, id: &PlaylistId, from: usize, to: usize) -> Result<()> {
        self.edit(id, |pl| pl.move_track(from, to))
    }

    pub fn set_title(&self, id: &PlaylistId, title: &str) -> Result<()> {
        self.edit(id, |pl| pl.set_title(title))
    }

    pub fn set_description(&self, id: &PlaylistId, text: &str) -> Result<()> {
        self.edit(id, |pl| pl.set_description(text))
    }

    /// Change le rôle d'un membre ou le révoque (propriétaire seulement).
    pub fn set_role(&self, id: &PlaylistId, user: PublicKey, role: Option<Role>) -> Result<()> {
        let entry = {
            let mut st = self.inner.lock();
            let e = st.playlists.get_mut(id).ok_or(Error::UnknownPlaylist)?;
            let entry = e.pl.set_role(user, role)?;
            self.inner.save(e);
            entry
        };
        if role.is_none() {
            // Plus rien à échanger avec ses appareils.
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
        self.inner.broadcast(
            id,
            None,
            Frame::Acl {
                entries: vec![entry],
            },
        );
        self.inner.emit(Event::PlaylistChanged(*id));
        Ok(())
    }

    // ── Invitations ────────────────────────────────────────────────────────

    /// Lien d'invitation (propriétaire seulement).
    pub fn invite(
        &self,
        id: &PlaylistId,
        role: Role,
        ttl: Duration,
        single_use: bool,
    ) -> Result<String> {
        let st = self.inner.lock();
        let e = st.playlists.get(id).ok_or(Error::UnknownPlaylist)?;
        let capability = e.pl.invite(role, ttl.as_millis() as u64, single_use)?;
        let view = e.pl.view();
        Ok(Invite {
            playlist: *id,
            title: view.title,
            inviter: self.inner.pseudo.clone(),
            track_count: view.tracks.len() as u32,
            host: self.addr(),
            capability,
        }
        .to_link())
    }

    /// Rejoint une playlist à partir d'un lien : se connecte à l'hôte, présente
    /// la capacité, télécharge le document et reste abonné.
    pub async fn join(&self, link: &str) -> Result<PlaylistId> {
        let invite = Invite::parse(link)?;
        if invite.is_expired(now_ms()) {
            return Err(Error::InviteExpired);
        }
        if !self.is_online() {
            return Err(Error::Network("hors ligne".into()));
        }
        let id = invite.playlist;
        let join = SharedPlaylist::join_entry(
            &self.inner.identity,
            invite.capability.clone(),
            self.inner.pseudo.clone(),
        );
        {
            let mut st = self.inner.lock();
            if let std::collections::hash_map::Entry::Vacant(slot) = st.playlists.entry(id) {
                let pl = SharedPlaylist::from_parts(
                    id,
                    self.inner.identity.clone(),
                    [join.clone()],
                    [],
                )?;
                slot.insert(Entry {
                    pl,
                    hints: vec![invite.host.clone()],
                });
            }
        }
        let host = invite.host.clone();
        if let Err(e) = self.inner.clone().connect(id, host, Some(join)).await {
            // Pas de copie fantôme si l'hôte a refusé.
            self.inner.lock().playlists.remove(&id);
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

    // ── Réseau ─────────────────────────────────────────────────────────────

    /// Éditions locales pas encore envoyées à un pair (connexion perdue).
    pub fn unsent_edits(&self) -> u32 {
        self.inner.lock().unsent.values().sum()
    }

    /// Nombre d'appareils connectés, toutes playlists confondues.
    pub fn connected_devices(&self) -> usize {
        let st = self.inner.lock();
        st.sessions
            .keys()
            .map(|(_, d)| *d.as_bytes())
            .collect::<HashSet<_>>()
            .len()
    }

    pub fn is_online(&self) -> bool {
        self.inner.online.load(Ordering::SeqCst)
    }

    /// Passe hors ligne (coupe toutes les connexions et refuse les entrantes)
    /// ou revient en ligne (et relance aussitôt le rattrapage).
    pub async fn set_online(&self, online: bool) {
        self.inner.online.store(online, Ordering::SeqCst);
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

    /// Tente tout de suite de joindre chaque appareil connu sans connexion
    /// ouverte, et attend la fin des poignées de main.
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
        peers.sort_by(|a, b| {
            a.playlist_title
                .cmp(&b.playlist_title)
                .then(a.pseudo.cmp(&b.pseudo))
        });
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
        self.state.lock().expect("état du nœud empoisonné")
    }

    pub(crate) fn emit(&self, e: Event) {
        let _ = self.events.send(e);
    }

    pub(crate) fn save_social(&self, log: &SocialLog) {
        if let Some(store) = &self.store {
            let _ = store.save_social(log);
        }
    }

    /// Retient l'adresse d'un appareil pour les connexions par clé seule (gossip).
    pub(crate) fn remember_addr(&self, addr: EndpointAddr) {
        if !addr.is_empty() && addr.id != self.identity.device() {
            self.memory.add_endpoint_info(addr);
        }
    }

    /// Envoie une trame à chaque appareil connecté d'un utilisateur (une fois
    /// par appareil). Renvoie `false` si aucun n'est connecté.
    pub(crate) fn send_to_user(&self, user: &PublicKey, frame: Frame) -> bool {
        let st = self.lock();
        let mut done = HashSet::new();
        for ((_, device), s) in &st.sessions {
            if &s.user == user && done.insert(*device.as_bytes()) {
                let _ = s.tx.send(frame.clone());
            }
        }
        !done.is_empty()
    }

    /// Envoie une trame à chaque appareil connecté, une fois.
    pub(crate) fn send_to_all(&self, frame: Frame) {
        let st = self.lock();
        let mut done = HashSet::new();
        for ((_, device), s) in &st.sessions {
            if done.insert(*device.as_bytes()) {
                let _ = s.tx.send(frame.clone());
            }
        }
    }

    fn save(&self, entry: &Entry) {
        if let Some(store) = &self.store {
            // Une écriture ratée ne doit pas casser la session : la copie en
            // mémoire reste juste, et la prochaine écriture réessaiera.
            let _ = store.save(&entry.pl, &entry.hints);
        }
    }

    /// Retient les adresses d'appareils de la playlist (sauf la nôtre) et
    /// transmet les nouvelles aux pairs connectés.
    fn learn(&self, id: &PlaylistId, addrs: impl IntoIterator<Item = EndpointAddr>) {
        let me = self.identity.device();
        let mut fresh = Vec::new();
        {
            let mut st = self.lock();
            let Some(entry) = st.playlists.get_mut(id) else {
                return;
            };
            for addr in addrs {
                if addr.id == me || addr.is_empty() {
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

    /// Appareils à joindre : connus, pas nous, sans session ni tentative récente.
    fn targets(&self, force: bool) -> Vec<(PlaylistId, EndpointAddr)> {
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

    /// Envoie une trame à tous les pairs connectés d'une playlist, sauf `except`.
    fn broadcast(&self, id: &PlaylistId, except: Option<PublicKey>, frame: Frame) {
        let st = self.lock();
        for ((p, device), s) in &st.sessions {
            if p == id && Some(*device) != except {
                let _ = s.tx.send(frame.clone());
            }
        }
    }

    fn hello(&self, id: &PlaylistId, join: Option<AclEntry>) -> Result<Frame> {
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

    /// Côté client : se connecte, fait la poignée de main puis garde la session.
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
            .map_err(|_| Error::Network("délai de connexion dépassé".into()))?
            .map_err(|e| Error::Network(e.to_string()))?;
        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| Error::Network(e.to_string()))?;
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
            _ => return Err(Error::Protocol("réponse inattendue".into())),
        };
        let remote = conn.remote_id();
        let user = self
            .lock()
            .playlists
            .get(&id)
            .and_then(|e| {
                e.pl.devices()
                    .into_iter()
                    .find(|(d, _)| *d == remote)
                    .map(|(_, u)| u)
            })
            .unwrap_or(remote);
        let inner = self.clone();
        // La session vit dans sa propre tâche ; la connexion est établie.
        let ready = inner.start_session(id, conn, true, user, send, recv, vv, acl_ids)?;
        if let Some(ready) = ready {
            tokio::spawn(ready);
        }
        Ok(())
    }

    /// Côté hôte : poignée de main d'une connexion entrante.
    async fn accept(self: Arc<Self>, conn: Connection) -> Result<()> {
        if !self.online.load(Ordering::SeqCst) {
            conn.close(0u32.into(), b"offline");
            return Ok(());
        }
        let (mut send, mut recv) = conn
            .accept_bi()
            .await
            .map_err(|e| Error::Network(e.to_string()))?;
        let Frame::Hello {
            playlist,
            cert,
            addr,
            join,
            vv,
            acl_ids,
        } = read_frame(&mut recv).await?
        else {
            return Err(Error::Protocol("Hello attendu".into()));
        };
        let refuse = |reason: &str| Frame::Refuse {
            reason: reason.to_owned(),
        };
        // QUIC prouve la clé d'appareil ; l'attestation la rattache à l'utilisateur.
        if cert.device != conn.remote_id() || cert.verify().is_err() {
            write_frame(&mut send, &refuse("attestation d'appareil invalide")).await?;
            return Ok(());
        }
        let verdict = self.admit(&playlist, &cert, join.as_ref());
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
            // Les autres pairs apprennent l'arrivée tout de suite.
            self.broadcast(
                &playlist,
                Some(cert.device),
                Frame::Acl { entries: vec![j] },
            );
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

    /// Décide d'accueillir un appareil : accueille son `Join` éventuel, puis
    /// vérifie que son utilisateur est membre.
    fn admit(
        &self,
        playlist: &PlaylistId,
        cert: &DeviceCert,
        join: Option<&AclEntry>,
    ) -> Result<Frame, &'static str> {
        let mut st = self.lock();
        let entry = st.playlists.get_mut(playlist).ok_or("playlist inconnue")?;
        if let Some(j) = join {
            let AclBody::Join {
                user, capability, ..
            } = &j.body
            else {
                return Err("entrée d'arrivée invalide");
            };
            if *user != cert.user {
                return Err("entrée d'arrivée invalide");
            }
            // L'expiration se juge ici, une fois, à l'accueil.
            if capability.is_expired(now_ms()) {
                return Err("invitation expirée");
            }
            if entry
                .pl
                .ingest_acl([j.clone()])
                .map(|v| !v.is_empty())
                .unwrap_or(false)
            {
                self.save(entry);
            }
        }
        match entry.pl.acl().role(&cert.user) {
            Some(_) => Ok(Frame::Welcome {
                addr: self.endpoint.addr(),
                vv: entry.pl.version_vector(),
                acl_ids: entry.pl.acl_ids(),
            }),
            None => Err("pas membre de cette playlist"),
        }
    }

    /// Enregistre la session, envoie ce qui manque à l'autre, puis renvoie la
    /// boucle de lecture (à attendre ou à lancer dans une tâche).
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
        // Deux appareils qui se joignent en même temps ouvrent deux connexions.
        // Les deux côtés gardent la même : celle ouverte par la plus petite clé.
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
            let acl: Vec<AclEntry> = entry
                .pl
                .acl_entries()
                .filter(|e| !theirs.contains(&e.id()))
                .cloned()
                .collect();
            let updates = entry.pl.missing_for(&their_vv);
            if !acl.is_empty() {
                let _ = tx.send(Frame::Acl { entries: acl });
            }
            if !updates.is_empty() {
                let _ = tx.send(Frame::Updates { updates });
            }
            let addrs: Vec<EndpointAddr> = entry
                .hints
                .iter()
                .filter(|a| a.id != device)
                .cloned()
                .collect();
            if !addrs.is_empty() {
                let _ = tx.send(Frame::Peers { addrs });
            }
            let presence = self.my_presence.lock().expect("présence empoisonnée").clone();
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
            {
                let mut st = inner.lock();
                // Ne retire que notre propre session (pas une plus récente).
                if st
                    .sessions
                    .get(&key)
                    .is_some_and(|s| s.conn.stable_id() == conn.stable_id())
                {
                    st.sessions.remove(&key);
                }
            }
            inner.emit(Event::PeersChanged);
        }))
    }

    /// Trame reçue d'un pair : intègre, enregistre, relaie ce qui était nouveau.
    fn handle(&self, id: PlaylistId, from: PublicKey, frame: Frame) {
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
                Frame::Presence { presence } => {
                    let Some(user) = st.sessions.get(&(id, from)).map(|s| s.user) else {
                        return;
                    };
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
                _ => None,
            };
            if relay.is_some() {
                self.save(entry);
            }
            // Un pair joint par son seul lien n'était connu que par sa clé
            // d'appareil : le journal donne maintenant son utilisateur.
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
    async fn accept(&self, conn: Connection) -> Result<(), AcceptError> {
        self.0
            .clone()
            .accept(conn)
            .await
            .map_err(AcceptError::from_err)
    }
}

fn leak_reason(reason: String) -> &'static str {
    // Les raisons de refus sont en nombre fini et courtes ; on évite d'allonger
    // l'enum d'erreur pour un texte venu du pair.
    match reason.as_str() {
        "invitation expirée" => "invitation expirée",
        "pas membre de cette playlist" => "pas membre de cette playlist",
        "playlist inconnue" => "playlist inconnue chez l'hôte",
        _ => "refusé par l'hôte",
    }
}

async fn write_frame(send: &mut SendStream, frame: &Frame) -> Result<()> {
    let bytes = serde_json::to_vec(frame)?;
    send.write_all(&(bytes.len() as u32).to_be_bytes())
        .await
        .map_err(|e| Error::Network(e.to_string()))?;
    send.write_all(&bytes)
        .await
        .map_err(|e| Error::Network(e.to_string()))?;
    Ok(())
}

async fn read_frame(recv: &mut RecvStream) -> Result<Frame> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len)
        .await
        .map_err(|e| Error::Network(e.to_string()))?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(Error::Protocol("trame trop grande".into()));
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf)
        .await
        .map_err(|e| Error::Network(e.to_string()))?;
    Ok(serde_json::from_slice(&buf)?)
}
