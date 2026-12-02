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

mod access;
mod crypto;
mod error;
mod listening;
mod network;
mod playlists;
pub mod social;
mod storage;

pub use access::{acl, invite};
pub use crypto::keys;
pub use listening::listen;
pub use network::{config, node};
pub use playlists::{activity, playlist, update};
pub use storage::store;

use access::link;
use crypto::codec;
use listening::session;
use network::service;

pub use acl::{AclEntry, Capability, Member, PlaylistId, Role, SignedCapability};
pub use activity::{Activity, ActivityKind, Undo, Version};
pub use config::{DnsChoice, NetworkConfig, RelayChoice};
pub use error::{Error, Result};
pub use invite::Invite;
/// Clé publique ed25519 (appareil ou utilisateur).
pub use iroh::PublicKey;
pub use keys::{DeviceCert, Identity, KeyStore, MemoryKeyStore, OsKeyStore};
pub use listen::{
    Command, GuestRights, ListenInvite, ListenStatus, PlaybackState, SessionId, Track, Upcoming,
};
pub use node::{Event, JournalEntry, JournalKind, LinkKind, NetDiagnostics, Node, PeerStatus};
pub use playlist::{
    PlaylistSettings, PlaylistView, RejectReason, Rejection, SharedPlaylist, TrackEntry, Visibility,
};
pub use service::Service;
pub use session::{ListenView, Participant, UpcomingView};
pub use social::{AVATAR_MAX_BYTES, AddedTrack, CommonPlaylist, Friend, ListenRecord, Presence};
pub use store::Store;
pub use update::SignedUpdate;

pub(crate) use mixtape_core::now_ms;
