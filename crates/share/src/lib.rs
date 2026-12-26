//! Serverless sharing, model side: keys, roles, signed capabilities, invitations,
//! Loro documents, synchronized listening and friends.
//!
//! This crate does no networking and has no runtime, so it compiles for the
//! browser. Transport (iroh, gossip, tokio) lives in `mixtape-p2p`, which
//! re-exports everything here.
//!
//! Read the crate bottom-up:
//!
//! - [`keys`]: device and user keys, kept in the platform vault;
//! - [`acl`]: playlist id, roles, signed capabilities and the member log;
//! - [`update`]: Loro update wrapped in a signed message;
//! - [`playlist`]: the shared document, rebuilt from accepted messages only;
//! - [`invite`]: `mixtape://join/…` invitation link;
//! - [`code`]: the short form of these links;
//! - [`activity`]: activity feed rebuilt from signed messages;
//! - [`listen`]: synchronized listening, guest rights, messages;
//! - [`social`]: friends, presence and the listen log;
//! - [`personal`]: what the devices of one person keep alike;
//! - [`config`]: relay and DNS directory addresses;
//! - [`store`]: full local copy.
//!
//! Loro stays confined here: the rest of the app only sees our own types
//! ([`PlaylistView`], [`TrackEntry`], [`mixtape_core::TrackRef`]).
//!
//! `link` and `codec` describe the wire format: they are public for
//! `mixtape-p2p`, not for the UI.

mod access;
mod crypto;
mod error;
mod listening;
mod playlists;
mod storage;

pub mod config;
pub mod personal;
pub mod social;

pub use access::{acl, code, invite, link};
pub use crypto::{codec, keys};
pub use listening::{listen, view};
pub use playlists::{activity, playlist, update};
pub use storage::store;

pub use acl::{AclEntry, Capability, Member, PlaylistId, Role, SignedCapability};
pub use activity::{Activity, ActivityKind, Undo, Version};
pub use config::{DnsChoice, NetworkConfig, RelayChoice};
pub use error::{Error, Result};
pub use invite::Invite;
/// Ed25519 public key (device or user).
pub use iroh_base::PublicKey;
pub use keys::{DeviceCert, Identity, KeyStore, MemoryKeyStore, OsKeyStore};
pub use listen::{
    Command, GuestRights, ListenInvite, ListenStatus, PlaybackState, SessionId, Track, Upcoming,
};
pub use playlist::{
    PlaylistSettings, PlaylistView, RejectReason, Rejection, SharedPlaylist, TrackEntry, Visibility,
};
pub use social::{
    APP_VERSION, AVATAR_MAX_BYTES, AddedTrack, CommonPlaylist, Compat, Friend, LinkKind,
    ListenRecord, PROTOCOL_VERSION, Presence,
};
pub use store::Store;
pub use update::SignedUpdate;
pub use view::{ListenView, Participant, UpcomingView};

pub(crate) use mixtape_core::now_ms;
