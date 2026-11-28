//! Écoute synchronisée et social, côté nœud.
//!
//! - L'hôte crée un topic gossip et diffuse l'état de lecture (battement de
//!   2 s, et à chaque changement). Il applique les votes et transmet les autres
//!   commandes des invités à l'application, si leurs droits le permettent.
//! - Un invité rejoint le topic par l'appareil de l'hôte (adresse du lien ou
//!   de l'invitation), annonce sa présence avec sa capacité, et mesure l'écart
//!   d'horloge avec l'hôte par ping (on garde l'échantillon au plus petit RTT).
//! - Chaque participant vérifie la signature de chaque message et la capacité
//!   de chaque invité : un pair qui n'a pas été invité est ignoré par tous.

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
use crate::social::ListenRecord;
use crate::{Error, Result, now_ms};

const HEARTBEAT: Duration = Duration::from_millis(1000);
/// Un participant muet depuis ce délai a quitté la session.
const PARTICIPANT_TIMEOUT_MS: u64 = 10_000;
const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
/// Durée de validité d'une invitation à écouter.
const LISTEN_INVITE_TTL_MS: u64 = 6 * 3600 * 1000;
/// Invité : sans nouvelle de l'hôte depuis ce délai, la session est finie.
const HOST_TIMEOUT_MS: u64 = 20_000;
/// Échantillons d'horloge gardés (le meilleur RTT récent est retenu).
const CLOCK_SAMPLES: usize = 8;

/// Un participant d'une session, vu d'ici.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub user: PublicKey,
    pub pseudo: Option<String>,
    pub provider: Option<String>,
    pub status: ListenStatus,
    /// Écart avec la position attendue, en ms (positif : en retard).
    pub offset_ms: Option<i64>,
    pub substitute: bool,
    pub is_host: bool,
    pub is_me: bool,
    pub rights: GuestRights,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingView {
    pub track: TrackRef,
    pub votes: usize,
    pub voted_by_me: bool,
}

/// Instantané d'une session pour l'interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenView {
    pub id: SessionId,
    pub title: String,
    pub playlist: Option<PlaylistId>,
    pub host: PublicKey,
    pub am_host: bool,
    /// Droits de la session (ce que l'hôte accorde à tous).
    pub rights: GuestRights,
    /// Ce que je peux faire, moi.
    pub my_rights: GuestRights,
    pub now: Option<PlaybackState>,
    /// Horloge de l'hôte moins la mienne (inconnue tant qu'aucun ping n'a abouti).
    pub clock_offset_ms: Option<i64>,
    pub upcoming: Vec<UpcomingView>,
    pub participants: Vec<Participant>,
    /// Au moins un voisin gossip.
    pub connected: bool,
    pub started_ms: u64,
}

impl ListenView {
    /// Position où l'hôte en est maintenant, selon mon horloge corrigée.
    pub fn expected_position_ms(&self) -> Option<u64> {
        let host_now = (now_ms() as i64 + self.clock_offset_ms?).max(0) as u64;
        self.now.as_ref().map(|s| s.position_at(host_now))
    }

    /// Plus grand écart absolu parmi les participants qui écoutent.
    pub fn max_drift_ms(&self) -> Option<u64> {
        self.participants
            .iter()
            .filter_map(|p| p.offset_ms)
            .map(|o| o.unsigned_abs())
            .max()
    }
}

#[derive(Debug, Clone)]
struct Seen {
    pseudo: Option<String>,
    provider: Option<String>,
    status: ListenStatus,
    offset_ms: Option<i64>,
    substitute: bool,
    /// Fin de validité de sa capacité (l'hôte : jamais).
    expires_ms: u64,
    last_seen_ms: u64,
}

pub(crate) struct ListenState {
    id: SessionId,
    title: String,
    playlist: Option<PlaylistId>,
    host: PublicKey,
    am_host: bool,
    /// Hôtes précédents, après un passage de main : leurs invitations restent
    /// valables et ils restent dans la session sans capacité.
    past_hosts: Vec<PublicKey>,
    rights: GuestRights,
    my_cap: Option<SignedSessionCapability>,
    /// File d'envoi : les messages partent dans l'ordre où ils sont émis.
    outbox: mpsc::UnboundedSender<Bytes>,
    tasks: Vec<tokio::task::AbortHandle>,
    seq: u64,
    now: Option<PlaybackState>,
    upcoming: Vec<Upcoming>,
    others: BTreeMap<[u8; 32], (PublicKey, Seen)>,
    /// Échantillon d'horloge retenu : (écart, RTT).
    clock: Option<(i64, u64)>,
    /// Derniers échantillons (écart, RTT), le plus récent à la fin.
    samples: std::collections::VecDeque<(i64, u64)>,
    /// Dernier message de l'hôte (invité).
    host_seen_ms: u64,
    me: Seen,
    started_ms: u64,
    ever: BTreeSet<[u8; 32]>,
    first_track: Option<String>,
    neighbors: usize,
    pings: u32,
    /// J'ai été l'hôte de cette session (et j'ai passé la main).
    was_host: bool,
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
                // L'hôte est sa propre horloge.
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
            },
            rx,
            sender,
        )
    }

    /// Retient un échantillon d'horloge ; l'écart retenu est celui du plus
    /// petit RTT parmi les derniers (il suit donc une dérive lente).
    fn add_sample(&mut self, offset: i64, rtt: u64) -> bool {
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

/// L'échantillon au plus petit RTT : le plus fiable.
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
        // La capacité fait entrer ; ensuite, les droits sont ceux que l'hôte
        // diffuse (signés) pour la session, qu'il peut changer à tout moment.
        if self.am_host {
            GuestRights::ALL
        } else if self.my_cap.is_some() || self.was_host {
            self.rights
        } else {
            GuestRights::default()
        }
    }

    /// Nouvel hôte de la session : chacun le reconnaît, l'ancien reste comme
    /// invité. L'horloge de référence change : les échantillons repartent de zéro.
    fn hand_over(&mut self, to: PublicKey, me: PublicKey, now: u64) {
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
            // Son premier état doit passer devant le dernier de l'ancien hôte.
            self.seq += 1;
        }
    }

    /// Capacité signée par l'hôte actuel ou par un hôte précédent.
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
    // ── Écoute synchronisée ────────────────────────────────────────────────

    /// Démarre une session dont cet appareil est l'hôte.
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

    fn listen_invite_for(&self, guest: Option<PublicKey>, ttl_ms: u64) -> Result<ListenInvite> {
        let st = self.inner.lock();
        let l = st
            .listen
            .as_ref()
            .filter(|l| l.am_host)
            .ok_or(Error::Forbidden("seul l'hôte invite"))?;
        Ok(ListenInvite {
            session: l.id,
            host_user: self.inner.identity.user(),
            host_pseudo: self.inner.pseudo.clone(),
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

    /// Lien d'invitation à la session en cours (hôte seulement).
    pub fn listen_link(&self, ttl: Duration) -> Result<String> {
        Ok(self
            .listen_invite_for(None, ttl.as_millis() as u64)?
            .to_link())
    }

    /// Invite un ami connecté : l'invitation passe par nos connexions de
    /// synchronisation, et il la reçoit comme une notification.
    pub fn invite_to_listen(&self, user: PublicKey) -> Result<()> {
        let invite = self.listen_invite_for(Some(user), LISTEN_INVITE_TTL_MS)?;
        let sent = self
            .inner
            .send_to_user(&user, Frame::ListenInvite { invite });
        if sent {
            Ok(())
        } else {
            Err(Error::Network("ami hors ligne".into()))
        }
    }

    /// Invitations à écouter reçues et pas encore traitées.
    pub fn listen_invites(&self) -> Vec<ListenInvite> {
        let now = now_ms();
        let mut st = self.inner.lock();
        st.listen_invites.retain(|i| !i.is_expired(now));
        st.listen_invites.clone()
    }

    pub fn decline_listen_invite(&self, id: &SessionId) {
        self.inner
            .lock()
            .listen_invites
            .retain(|i| &i.session != id);
        self.inner.emit(Event::ListenChanged);
    }

    /// Rejoint une session à partir d'un lien `mixtape://listen/…`.
    pub async fn join_listening_link(&self, link: &str) -> Result<()> {
        self.join_listening(ListenInvite::parse(link)?).await
    }

    /// Rejoint une session : vérifie la capacité, puis entre dans le topic par
    /// l'appareil de l'hôte.
    pub async fn join_listening(&self, invite: ListenInvite) -> Result<()> {
        let me = self.inner.identity.clone();
        invite
            .capability
            .verify(&invite.session, &invite.host_user, &me.user(), now_ms())?;
        if !self.is_online() {
            return Err(Error::Network("hors ligne".into()));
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
        .map_err(|_| Error::Network("l'hôte ne répond pas".into()))?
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
            Seen {
                status: ListenStatus::Buffering,
                ..self.inner.my_seen()
            },
        );
        self.inner
            .lock()
            .listen_invites
            .retain(|i| i.session != invite.session);
        self.inner.install_listen(st, receiver, sender, outbox);
        Ok(())
    }

    /// Hôte : nouvel état de lecture et prochains titres (les votes sont gardés).
    pub fn publish_playback(&self, now: Option<PlaybackState>, upcoming: Vec<TrackRef>) {
        let msg = {
            let mut st = self.inner.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.am_host) else {
                return;
            };
            let mut votes: HashMap<String, Vec<PublicKey>> = l
                .upcoming
                .drain(..)
                .map(|u| (track_key(&u.track.0), u.votes))
                .collect();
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

    /// Invité : où j'en suis (envoyé tout de suite si l'état change, puis au battement).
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

    /// Commande d'un participant. Chez l'hôte, seuls les votes passent par ici
    /// (le reste, il le fait lui-même sur son lecteur).
    pub fn listen_command(&self, cmd: Command) -> Result<()> {
        let (am_host, rights) = {
            let st = self.inner.lock();
            let l = st
                .listen
                .as_ref()
                .ok_or(Error::Forbidden("pas de session"))?;
            (l.am_host, l.my_rights())
        };
        if !rights.allows(&cmd) {
            return Err(Error::Forbidden("l'hôte n'a pas accordé ce droit"));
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

    /// Hôte : demande à un invité décalé de se recaler.
    pub fn resync(&self, user: PublicKey) {
        self.inner.listen_send(Msg::Resync { user });
    }

    /// Hôte : change ce que les invités peuvent faire.
    pub fn set_listen_rights(&self, rights: GuestRights) {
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

    /// Hôte : passe la main à un participant présent, qui pilote désormais la
    /// lecture ; on reste dans la session comme invité.
    pub fn transfer_host(&self, to: PublicKey) -> Result<()> {
        {
            let st = self.inner.lock();
            let l = st
                .listen
                .as_ref()
                .filter(|l| l.am_host)
                .ok_or(Error::Forbidden("seul l'hôte passe la main"))?;
            if !l.others.contains_key(to.as_bytes()) {
                return Err(Error::Forbidden("ce participant n'est plus là"));
            }
        }
        // Signé en tant qu'hôte, avant de le devenir plus.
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

    /// Quitte la session (l'hôte la termine pour tous).
    pub fn leave_listening(&self) {
        let am_host = match self.inner.lock().listen.as_ref() {
            Some(l) => l.am_host,
            None => return,
        };
        self.inner
            .listen_send(if am_host { Msg::End } else { Msg::Leave });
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
        }];
        participants.extend(l.others.values().map(|(user, s)| Participant {
            user: *user,
            pseudo: s.pseudo.clone(),
            provider: s.provider.clone(),
            status: s.status,
            offset_ms: if *user == l.host {
                Some(0)
            } else {
                s.offset_ms
            },
            substitute: s.substitute,
            is_host: *user == l.host,
            is_me: false,
            rights: if *user == l.host {
                GuestRights::ALL
            } else {
                l.rights
            },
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
        })
    }
}

impl Inner {
    fn my_seen(&self) -> Seen {
        let presence = self
            .my_presence
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Seen {
            pseudo: self.pseudo.clone(),
            provider: presence.providers.first().cloned(),
            status: ListenStatus::Paused,
            offset_ms: None,
            substitute: false,
            expires_ms: u64::MAX,
            last_seen_ms: now_ms(),
        }
    }

    /// Enregistre la session et lance la lecture du topic et le battement.
    fn install_listen(
        self: &Arc<Self>,
        mut st: ListenState,
        mut receiver: GossipReceiver,
        sender: GossipSender,
        mut outbox: mpsc::UnboundedReceiver<Bytes>,
    ) {
        let id = st.id;
        // Un seul envoyeur : l'ordre des messages est celui de leur émission.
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
        // L'envoyeur n'est pas interrompu : il s'arrête de lui-même quand la
        // session (et sa file) disparaît, après avoir envoyé le dernier message
        // (« fin de session », « départ »), sinon perdu en route.
        drop(writer);
        st.tasks = vec![reader.abort_handle(), beat.abort_handle()];
        let first = if st.am_host {
            st.state_msg()
        } else {
            st.presence_msg()
        };
        self.lock().listen = Some(st);
        self.listen_send(first);
        self.emit(Event::ListenChanged);
    }

    fn neighbors(&self, id: SessionId, delta: i32) {
        let mut st = self.lock();
        if let Some(l) = st.listen.as_mut().filter(|l| l.id == id) {
            l.neighbors = (l.neighbors as i32 + delta).max(0) as usize;
        }
        drop(st);
        self.emit(Event::ListenChanged);
    }

    /// Signe et diffuse un message sur le topic de la session en cours.
    pub(crate) fn listen_send(&self, msg: Msg) {
        let st = self.lock();
        let Some(l) = st.listen.as_ref() else { return };
        let env = Envelope::sign(
            l.id,
            self.identity.cert().clone(),
            self.identity.device_secret(),
            msg,
        );
        let _ = l.outbox.send(Bytes::from(env.to_bytes()));
    }

    /// Battement : état (hôte), présence et pings (invité), départs.
    /// Renvoie `false` si la session n'existe plus.
    fn heartbeat(&self, id: SessionId, n: u64) -> bool {
        let now = now_ms();
        let (msgs, gone) = {
            let mut st = self.lock();
            let Some(l) = st.listen.as_mut().filter(|l| l.id == id) else {
                return false;
            };
            // Hôte silencieux (fermé sans prévenir) : la session est finie.
            if !l.am_host && now.saturating_sub(l.host_seen_ms) > HOST_TIMEOUT_MS {
                drop(st);
                self.end_listen();
                return false;
            }
            let before = l.others.len();
            // Partis, ou dont l'invitation a expiré.
            l.others.retain(|_, (_, s)| {
                now.saturating_sub(s.last_seen_ms) < PARTICIPANT_TIMEOUT_MS && now < s.expires_ms
            });
            let gone = l.others.len() != before;
            let mut msgs = Vec::new();
            if n.is_multiple_of(2) {
                msgs.push(if l.am_host {
                    l.state_msg()
                } else {
                    l.presence_msg()
                });
                if l.am_host {
                    msgs.push(l.presence_msg());
                }
            }
            // Pings serrés au début (premiers échantillons), puis espacés.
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

    fn on_gossip(&self, id: SessionId, bytes: &[u8]) {
        let Ok(env) = Envelope::from_bytes(bytes) else {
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
            // Un invité doit être connu (capacité vérifiée) pour être écouté.
            let known = is_host || l.others.contains_key(user.as_bytes());
            match env.msg {
                Msg::State {
                    seq,
                    title,
                    now: playing,
                    upcoming,
                    rights,
                } if is_host => {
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
                Msg::Presence {
                    capability,
                    pseudo,
                    provider,
                    status,
                    offset_ms,
                    substitute,
                } => {
                    // Admis : l'hôte, ou un invité dont la capacité est valable.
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
                            // Le nouvel arrivant reçoit l'état sans attendre le battement.
                            reply = Some(l.state_msg());
                        } else if fresh && l.was_host {
                            // Arrivé par une invitation de l'ancien hôte : il le prend
                            // encore pour l'hôte, on lui redit à qui la main est passée.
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
                                events.push(Event::ListenCommand {
                                    from: user,
                                    pseudo,
                                    cmd,
                                });
                            }
                        }
                    }
                }
                Msg::Ping { nonce, t0 } if l.am_host && known => {
                    reply = Some(Msg::Pong {
                        to: env.cert.device,
                        nonce,
                        t0,
                        t1: now,
                    });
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
                        // Premier état du nouvel hôte, sans attendre le battement.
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

    fn apply_vote(&self, user: PublicKey, key: &str) {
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

    /// Ferme la session locale et l'inscrit au journal si on a écouté ensemble.
    pub(crate) fn end_listen(&self) {
        let ended = self.lock().listen.take();
        let Some(l) = ended else { return };
        let minutes = (now_ms().saturating_sub(l.started_ms) / 60_000) as u32;
        let users: Vec<PublicKey> = l
            .ever
            .iter()
            .filter_map(|b| PublicKey::from_bytes(b).ok())
            .collect();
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

    /// Invitation à écouter reçue d'un ami par une connexion de synchronisation.
    pub(crate) fn on_listen_invite(&self, from_user: PublicKey, invite: ListenInvite) {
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
                || st
                    .listen_invites
                    .iter()
                    .any(|i| i.session == invite.session)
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
        // Le bon échantillon sort de la fenêtre : on suit les suivants.
        w.pop_front();
        w.pop_front();
        w.push_back((15, 35));
        assert_eq!(best_sample(&w), Some((15, 35)));
    }
}
