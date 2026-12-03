//! Partage sans serveur, côté modèle : clés, rôles, capacités signées, invitations,
//! documents Loro, écoute synchronisée et amis.
//!
//! Ce crate ne fait aucun réseau et n'a pas de runtime : il se compile pour le
//! navigateur. Le transport (iroh, gossip, tokio) est dans `mixtape-sync`, qui
//! réexporte tout ceci pour ses utilisateurs.
//!
//! Le crate se lit de bas en haut :
//!
//! - [`keys`] : clé d'appareil et clé d'utilisateur, gardées dans le coffre de la plateforme ;
//! - [`acl`] : identifiant de playlist, rôles, capacités signées et journal des membres ;
//! - [`update`] : mise à jour Loro enveloppée dans un message signé ;
//! - [`playlist`] : le document partagé, reconstruit à partir des seuls messages acceptés ;
//! - [`invite`] : lien d'invitation `mixtape://join/…` ;
//! - [`activity`] : fil d'activité reconstruit à partir des messages signés ;
//! - [`listen`] : écoute synchronisée, droits des invités, messages ;
//! - [`social`] : amis, présence et journal des écoutes ;
//! - [`config`] : adresses de relais et d'annuaire DNS ;
//! - [`store`] : copie locale complète.
//!
//! Loro reste confiné ici : le reste de l'app ne voit que nos propres types
//! ([`PlaylistView`], [`TrackEntry`], [`mixtape_core::TrackRef`]).
//!
//! `link` et `codec` décrivent le format sur le fil : ils sont publics pour
//! `mixtape-sync`, pas pour l'interface.

mod access;
mod crypto;
mod error;
mod listening;
mod playlists;
mod storage;

pub mod config;
pub mod social;

pub use access::{acl, invite, link};
pub use crypto::{codec, keys};
pub use listening::{listen, view};
pub use playlists::{activity, playlist, update};
pub use storage::store;

pub use acl::{AclEntry, Capability, Member, PlaylistId, Role, SignedCapability};
pub use activity::{Activity, ActivityKind, Undo, Version};
pub use config::{DnsChoice, NetworkConfig, RelayChoice};
pub use error::{Error, Result};
pub use invite::Invite;
/// Clé publique ed25519 (appareil ou utilisateur).
pub use iroh_base::PublicKey;
pub use keys::{DeviceCert, Identity, KeyStore, MemoryKeyStore, OsKeyStore};
pub use listen::{
    Command, GuestRights, ListenInvite, ListenStatus, PlaybackState, SessionId, Track, Upcoming,
};
pub use playlist::{
    PlaylistSettings, PlaylistView, RejectReason, Rejection, SharedPlaylist, TrackEntry, Visibility,
};
pub use social::{
    AVATAR_MAX_BYTES, AddedTrack, CommonPlaylist, Friend, LinkKind, ListenRecord, Presence,
};
pub use store::Store;
pub use update::SignedUpdate;
pub use view::{ListenView, Participant, UpcomingView};

pub(crate) use mixtape_core::now_ms;
