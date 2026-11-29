//! Écoute synchronisée : types, capacité d'invité et messages signés.
//!
//! Une session vit sur un topic iroh-gossip. L'hôte pilote : il diffuse l'état
//! de lecture (piste, position, lecture ou pause) avec l'heure de son horloge.
//! Chaque invité lit la piste **avec son propre compte** et rattrape la
//! position, corrigée de l'écart d'horloge mesuré par ping.
//!
//! Les droits des invités suivent le modèle des invitations de playlist : une
//! capacité signée par la clé d'utilisateur de l'hôte, avec droits et
//! expiration. Gossip ne signe rien et ne dit pas qui a écrit un message :
//! chaque message est donc enveloppé et signé par l'appareil de son auteur,
//! attesté par sa clé d'utilisateur. Tout participant vérifie tout.

use std::fmt;
use std::str::FromStr;

use iroh::{EndpointAddr, PublicKey, SecretKey, Signature};
use mixtape_core::{ProviderId, TrackRef};
use serde::{Deserialize, Serialize};

use crate::codec;
use crate::keys::DeviceCert;
use crate::{Error, Result};

pub const LISTEN_SCHEME: &str = "mixtape://listen/";

/// Identifiant d'une session : c'est le topic gossip.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(pub [u8; 32]);

impl SessionId {
    pub fn random() -> Self {
        Self(codec::random())
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&codec::hex(&self.0))
    }
}

impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SessionId({}…)", &codec::hex(&self.0)[..8])
    }
}

impl FromStr for SessionId {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        let bytes = data_encoding::HEXLOWER
            .decode(s.as_bytes())
            .map_err(|_| Error::BadInvite("session illisible".into()))?;
        Ok(Self(bytes.try_into().map_err(|_| {
            Error::BadInvite("session illisible".into())
        })?))
    }
}

impl Serialize for SessionId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for SessionId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Ce qu'un invité peut faire en plus d'écouter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GuestRights {
    pub pause: bool,
    pub skip: bool,
    pub add: bool,
}

impl GuestRights {
    /// L'hôte seul pilote ; les invités peuvent proposer et voter.
    pub const HOST_ONLY: Self = Self {
        pause: false,
        skip: false,
        add: true,
    };
    /// Contrôle partagé pour tous les participants.
    pub const ALL: Self = Self {
        pause: true,
        skip: true,
        add: true,
    };

    pub fn allows(&self, cmd: &Command) -> bool {
        match cmd {
            // Lecture, pause et position : le même droit de contrôle.
            Command::Pause | Command::Resume | Command::Seek(_) => self.pause,
            Command::Skip | Command::Previous | Command::Play(_) => self.skip,
            Command::Add(_) | Command::Vote(_) => self.add,
        }
    }

    /// Le plus petit des deux : un invité n'a jamais plus que la session.
    pub fn min(self, other: Self) -> Self {
        Self {
            pause: self.pause && other.pause,
            skip: self.skip && other.skip,
            add: self.add && other.add,
        }
    }
}

/// Piste sérialisable (la référence du cœur n'a pas de serde).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track(pub TrackRef);

#[derive(Serialize, Deserialize)]
struct TrackRepr {
    provider: String,
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    isrc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duration_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    artwork_url: Option<String>,
}

impl Serialize for Track {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let t = &self.0;
        TrackRepr {
            provider: t.provider.as_str().to_owned(),
            id: t.id.clone(),
            isrc: t.isrc.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            duration_ms: t.duration_ms,
            artwork_url: t.artwork_url.clone(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Track {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let r = TrackRepr::deserialize(d)?;
        let provider: ProviderId = r
            .provider
            .parse()
            .map_err(|_| serde::de::Error::custom("service inconnu"))?;
        let mut t = TrackRef::new(provider, r.id);
        t.isrc = r.isrc;
        t.title = r.title;
        t.artwork_url = r.artwork_url;
        t.artist = r.artist;
        t.duration_ms = r.duration_ms;
        Ok(Self(t))
    }
}

/// Clé courte d'une piste, pour les votes.
pub fn track_key(t: &TrackRef) -> String {
    format!("{}:{}", t.provider.as_str(), t.id)
}

/// Droit d'entrer dans une session, signé par l'hôte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCapability {
    pub session: SessionId,
    /// Clé d'utilisateur de l'hôte.
    pub host: PublicKey,
    /// Invité désigné, ou `None` pour un lien que n'importe qui peut ouvrir.
    pub guest: Option<PublicKey>,
    pub rights: GuestRights,
    pub expires_at_ms: u64,
    pub nonce: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedSessionCapability {
    pub capability: SessionCapability,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

impl SignedSessionCapability {
    pub fn issue(
        host: &SecretKey,
        session: SessionId,
        guest: Option<PublicKey>,
        rights: GuestRights,
        expires_at_ms: u64,
    ) -> Self {
        let capability = SessionCapability {
            session,
            host: host.public(),
            guest,
            rights,
            expires_at_ms,
            nonce: codec::hex(&codec::random::<12>()),
        };
        let signature = host.sign(&codec::signing_bytes("listen-capability", &capability));
        Self {
            capability,
            signature,
        }
    }

    /// Signature de l'hôte attendu, session, invité désigné et expiration.
    pub fn verify(
        &self,
        session: &SessionId,
        host: &PublicKey,
        user: &PublicKey,
        now_ms: u64,
    ) -> Result<()> {
        let c = &self.capability;
        if &c.session != session || &c.host != host {
            return Err(Error::BadInvite("capacité d'une autre session".into()));
        }
        if c.guest.is_some_and(|g| &g != user) {
            return Err(Error::BadInvite(
                "invitation destinée à quelqu'un d'autre".into(),
            ));
        }
        if now_ms >= c.expires_at_ms {
            return Err(Error::InviteExpired);
        }
        c.host
            .verify(
                &codec::signing_bytes("listen-capability", c),
                &self.signature,
            )
            .map_err(|_| Error::BadSignature)
    }
}

/// Invitation à une écoute : lien `mixtape://listen/…` ou trame directe à un ami.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenInvite {
    pub session: SessionId,
    pub host_user: PublicKey,
    pub host_pseudo: Option<String>,
    pub host: EndpointAddr,
    /// Titre de la session (souvent la playlist écoutée).
    pub title: String,
    /// Playlist partagée écoutée, s'il y en a une.
    #[serde(default)]
    pub playlist: Option<crate::acl::PlaylistId>,
    pub capability: SignedSessionCapability,
}

impl ListenInvite {
    /// Lien court (format compact), ou JSON si l'invitation sort du format.
    pub fn to_link(&self) -> String {
        match crate::link::encode_listen(self) {
            Some(body) => format!("{LISTEN_SCHEME}{body}"),
            None => codec::to_link(LISTEN_SCHEME, self),
        }
    }

    pub fn parse(link: &str) -> Result<Self> {
        let body = link.trim();
        let body = body.strip_prefix(LISTEN_SCHEME).unwrap_or(body);
        let invite: ListenInvite = match crate::link::decode_listen(body) {
            Some(compact) => compact?,
            // Anciens liens : JSON en base64.
            None => codec::from_link(LISTEN_SCHEME, link)?,
        };
        if invite.capability.capability.session != invite.session
            || invite.capability.capability.host != invite.host_user
        {
            return Err(Error::BadInvite("lien incohérent".into()));
        }
        Ok(invite)
    }

    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.capability.capability.expires_at_ms
    }
}

/// État de lecture diffusé par l'hôte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackState {
    pub track: Track,
    pub playing: bool,
    /// Position au moment `at_ms`.
    pub position_ms: u64,
    /// Horloge de l'hôte.
    pub at_ms: u64,
}

impl PlaybackState {
    /// Position attendue à l'instant `host_now_ms` (horloge de l'hôte).
    pub fn position_at(&self, host_now_ms: u64) -> u64 {
        let pos = if self.playing {
            self.position_ms + host_now_ms.saturating_sub(self.at_ms)
        } else {
            self.position_ms
        };
        match self.track.0.duration_ms {
            Some(d) => pos.min(d as u64),
            None => pos,
        }
    }
}

/// Demande d'un invité à l'hôte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Pause,
    Resume,
    Skip,
    /// Piste précédente (ou retour au début, comme le bouton du lecteur).
    Previous,
    /// Aller à cette position de la piste en cours, en ms.
    Seek(u64),
    /// Lire ce titre maintenant.
    Play(Track),
    /// Proposer un titre (ajouté à la suite par l'hôte).
    Add(Track),
    /// Voter pour un des prochains titres (clé de [`track_key`]) ; revoter retire le vote.
    Vote(String),
}

/// Où en est un participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListenStatus {
    Listening,
    Buffering,
    Paused,
    /// Décalé au-delà du seuil, malgré les corrections.
    Drifted,
}

/// Titre à venir, avec ses votes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upcoming {
    pub track: Track,
    pub votes: Vec<PublicKey>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Msg {
    /// État complet de la session, par l'hôte (aussi en battement régulier).
    State {
        seq: u64,
        title: String,
        now: Option<PlaybackState>,
        upcoming: Vec<Upcoming>,
        rights: GuestRights,
    },
    /// Où en est un participant (régulier). Un invité y joint sa capacité :
    /// tout participant, même arrivé plus tard, peut la vérifier.
    Presence {
        capability: Option<SignedSessionCapability>,
        pseudo: Option<String>,
        provider: Option<String>,
        status: ListenStatus,
        offset_ms: Option<i64>,
        /// Lit une version équivalente chez un autre service.
        substitute: bool,
    },
    Command {
        cmd: Command,
    },
    Ping {
        nonce: u64,
        t0: u64,
    },
    Pong {
        to: PublicKey,
        nonce: u64,
        t0: u64,
        t1: u64,
    },
    /// L'hôte demande à un invité de se recaler.
    Resync {
        user: PublicKey,
    },
    Leave,
    /// Fin de la session, par l'hôte.
    End,
    /// L'hôte passe la main à ce participant, qui devient l'hôte de la session.
    Handover {
        to: PublicKey,
    },
}

/// Message gossip signé par l'appareil de son auteur.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Envelope {
    pub session: SessionId,
    pub cert: DeviceCert,
    pub sent_ms: u64,
    pub msg: Msg,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

#[derive(Serialize)]
struct EnvelopeBody<'a> {
    session: &'a SessionId,
    cert: &'a DeviceCert,
    sent_ms: u64,
    msg: &'a Msg,
}

impl Envelope {
    pub fn sign(session: SessionId, cert: DeviceCert, device: &SecretKey, msg: Msg) -> Self {
        let sent_ms = crate::now_ms();
        let signature = device.sign(&codec::signing_bytes(
            "listen",
            &EnvelopeBody {
                session: &session,
                cert: &cert,
                sent_ms,
                msg: &msg,
            },
        ));
        Self {
            session,
            cert,
            sent_ms,
            msg,
            signature,
        }
    }

    pub fn verify(&self, session: &SessionId) -> Result<()> {
        if &self.session != session {
            return Err(Error::Protocol("message d'une autre session".into()));
        }
        self.cert.verify()?;
        self.cert
            .device
            .verify(
                &codec::signing_bytes(
                    "listen",
                    &EnvelopeBody {
                        session: &self.session,
                        cert: &self.cert,
                        sent_ms: self.sent_ms,
                        msg: &self.msg,
                    },
                ),
                &self.signature,
            )
            .map_err(|_| Error::BadSignature)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("sérialisation d'un type maison")
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Identity;

    #[test]
    fn new_commands_follow_the_rights() {
        let t = Track(TrackRef::new(ProviderId::YtMusic, "x"));
        let only = GuestRights::HOST_ONLY;
        // Hôte seul : on propose et on vote, on ne pilote pas.
        assert!(!only.allows(&Command::Seek(1000)));
        assert!(!only.allows(&Command::Play(t.clone())));
        assert!(!only.allows(&Command::Previous));
        assert!(only.allows(&Command::Add(t.clone())));
        let all = GuestRights::ALL;
        for cmd in [
            Command::Seek(5),
            Command::Play(t.clone()),
            Command::Previous,
            Command::Pause,
        ] {
            assert!(all.allows(&cmd), "{cmd:?}");
        }
        // Pause sans saut : la position suit le droit de pause, la piste celui de saut.
        let pause_only = GuestRights {
            pause: true,
            skip: false,
            add: false,
        };
        assert!(pause_only.allows(&Command::Seek(5)));
        assert!(!pause_only.allows(&Command::Play(t)));
    }

    #[test]
    fn tracks_keep_their_artwork_on_the_wire() {
        let mut t = TrackRef::new(ProviderId::SoundCloud, "42");
        t.title = Some("Titre".into());
        t.artwork_url = Some("https://i1.sndcdn.com/a-t500x500.jpg".into());
        let json = serde_json::to_string(&Command::Play(Track(t.clone()))).unwrap();
        let back: Command = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Command::Play(Track(t)));
        // Message d'un pair plus ancien, sans pochette : toujours lisible.
        let old: Track = serde_json::from_str(r#"{"provider":"ytmusic","id":"v"}"#).unwrap();
        assert_eq!(old.0.artwork_url, None);
    }

    #[test]
    fn capability_checks_host_guest_and_expiry() {
        let host = Identity::generate();
        let guest = Identity::generate();
        let other = Identity::generate();
        let s = SessionId::random();
        let cap = SignedSessionCapability::issue(
            host.user_secret(),
            s,
            Some(guest.user()),
            GuestRights::HOST_ONLY,
            1_000,
        );
        cap.verify(&s, &host.user(), &guest.user(), 10).unwrap();
        assert!(cap.verify(&s, &host.user(), &other.user(), 10).is_err());
        assert!(cap.verify(&s, &host.user(), &guest.user(), 2_000).is_err());
        let mut forged = cap.clone();
        forged.capability.rights = GuestRights::ALL;
        assert!(forged.verify(&s, &host.user(), &guest.user(), 10).is_err());
    }

    #[test]
    fn envelope_rejects_tampering_and_link_round_trips() {
        let me = Identity::generate();
        let s = SessionId::random();
        let env = Envelope::sign(s, me.cert().clone(), me.device_secret(), Msg::Leave);
        env.verify(&s).unwrap();
        let mut forged = Envelope::from_bytes(&env.to_bytes()).unwrap();
        forged.msg = Msg::End;
        assert!(forged.verify(&s).is_err());

        let invite = ListenInvite {
            session: s,
            host_user: me.user(),
            host_pseudo: Some("Sacha".into()),
            host: EndpointAddr::new(me.device()),
            title: "Route du dimanche".into(),
            playlist: None,
            capability: SignedSessionCapability::issue(
                me.user_secret(),
                s,
                None,
                GuestRights::ALL,
                u64::MAX,
            ),
        };
        assert_eq!(ListenInvite::parse(&invite.to_link()).unwrap(), invite);
    }

    #[test]
    fn compact_listen_links_keep_every_detail() {
        let me = Identity::generate();
        let guest = Identity::generate();
        let s = SessionId::random();
        let host: EndpointAddr = serde_json::from_value(serde_json::json!({
            "id": me.device(),
            "addrs": [
                { "Relay": "https://euc1-1.relay.n0.iroh.link./" },
                { "Ip": "192.168.1.36:60228" }
            ]
        }))
        .unwrap();
        let invite = ListenInvite {
            session: s,
            host_user: me.user(),
            host_pseudo: Some("iSweat".into()),
            host,
            title: "Coucou".into(),
            playlist: Some(crate::acl::PlaylistId::new(me.user())),
            capability: SignedSessionCapability::issue(
                me.user_secret(),
                s,
                Some(guest.user()),
                GuestRights::HOST_ONLY,
                1_795_904_880_631,
            ),
        };
        let link = invite.to_link();
        // Cas le plus chargé (invité désigné et playlist) : encore bien court.
        assert!(link.len() < 450, "{} caractères", link.len());
        let back = ListenInvite::parse(&link).unwrap();
        assert_eq!(back.capability, invite.capability);
        back.capability
            .verify(&s, &me.user(), &guest.user(), 0)
            .expect("signature toujours valable");
        assert_eq!(
            (
                back.title.as_str(),
                back.host_pseudo.as_deref(),
                back.playlist
            ),
            ("Coucou", Some("iSweat"), invite.playlist)
        );
        assert_eq!(back.host.id, invite.host.id);

        // Ancien lien JSON : toujours lisible.
        let old = codec::to_link(LISTEN_SCHEME, &invite);
        assert!(old.len() > link.len() * 2);
        assert_eq!(ListenInvite::parse(&old).unwrap(), invite);

        // Droits gonflés dans un lien court : la signature ne tient plus.
        let mut forged = invite.clone();
        forged.capability.capability.rights = GuestRights::ALL;
        let forged = ListenInvite::parse(&forged.to_link()).unwrap();
        assert!(
            forged
                .capability
                .verify(&s, &me.user(), &guest.user(), 0)
                .is_err()
        );
    }

    #[test]
    fn position_advances_only_while_playing() {
        let mut t = TrackRef::new(ProviderId::YtMusic, "x");
        t.duration_ms = Some(10_000);
        let st = PlaybackState {
            track: Track(t),
            playing: true,
            position_ms: 1_000,
            at_ms: 5_000,
        };
        assert_eq!(st.position_at(6_500), 2_500);
        assert_eq!(st.position_at(99_000), 10_000);
        let paused = PlaybackState {
            playing: false,
            ..st
        };
        assert_eq!(paused.position_at(6_500), 1_000);
    }
}
