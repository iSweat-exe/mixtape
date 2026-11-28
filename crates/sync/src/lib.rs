//! Partage P2P sans serveur : iroh, documents Loro, invitations et rôles.
//!
//! Le crate se lit de bas en haut :
//!
//! - [`keys`] : clé d'appareil et clé d'utilisateur, gardées dans le coffre de l'OS ;
//! - [`acl`] : identifiant de playlist, rôles, capacités signées et journal des membres ;
//! - [`update`] : mise à jour Loro enveloppée dans un message signé ;
//! - [`playlist`] : le document partagé, reconstruit à partir des seuls messages acceptés ;
//! - [`invite`] : lien d'invitation `mixtape://join/…` ;
//! - [`activity`] : fil d'activité reconstruit à partir des messages signés ;
//! - [`listen`] : écoute synchronisée sur iroh-gossip, droits des invités ;
//! - [`social`] : amis, présence et journal des écoutes ;
//! - [`config`] : adresses de relais et d'annuaire DNS ;
//! - [`store`] : copie locale complète, sur disque ;
//! - [`node`] : le transport iroh, le rattrapage par vecteurs de version et le diagnostic ;
//! - [`Service`] : le nœud avec son runtime, pour une application sans tokio.
//!
//! Loro reste confiné ici : le reste de l'app ne voit que nos propres types
//! ([`PlaylistView`], [`TrackEntry`], [`mixtape_core::TrackRef`]).

pub mod acl;
pub mod activity;
mod codec;
pub mod config;
mod error;
pub mod invite;
pub mod keys;
pub mod listen;
pub mod node;
pub mod playlist;
mod service;
mod session;
pub mod social;
pub mod store;
pub mod update;

pub use activity::{Activity, ActivityKind, Undo};
pub use acl::{AclEntry, Capability, Member, PlaylistId, Role, SignedCapability};
pub use config::{DnsChoice, NetworkConfig, RelayChoice};
pub use error::{Error, Result};
pub use invite::Invite;
pub use keys::{DeviceCert, Identity, KeyStore, MemoryKeyStore, OsKeyStore};
pub use listen::{
    Command, GuestRights, ListenInvite, ListenStatus, PlaybackState, SessionId, Track, Upcoming,
};
pub use node::{Event, LinkKind, NetDiagnostics, Node, PeerStatus};
pub use session::{ListenView, Participant, UpcomingView};
pub use playlist::{PlaylistView, RejectReason, Rejection, SharedPlaylist, TrackEntry};
pub use service::Service;
pub use social::{AddedTrack, CommonPlaylist, Friend, ListenRecord, Presence};
pub use store::Store;
pub use update::SignedUpdate;
/// Clé publique ed25519 (appareil ou utilisateur).
pub use iroh::PublicKey;

/// Horloge murale en millisecondes depuis l'époque Unix.
pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
