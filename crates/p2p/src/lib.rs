//! Serverless P2P sharing, transport side: the iroh node, gossip broadcast, the listening
//! session and the service with its own runtime.
//!
//! The model (keys, roles, invitations, Loro documents, friends, listening rights) lives in
//! `mixtape-share`, portable and network-free. It is re-exported here wholesale so a
//! transport client only needs one crate. Clients that need only the model
//! (`mixtape-userdata`, a future web client) depend on `mixtape-share` directly and pull in
//! neither `iroh` nor `tokio`.
//!
//! Here:
//!
//! - [`node`]: the iroh transport, version-vector catch-up and diagnostics;
//! - `session`: synchronized listening over iroh-gossip;
//! - [`Service`]: the node with its own runtime, for an application without tokio.

mod listening;
mod network;
pub mod pairing;

pub use mixtape_share::*;
pub use network::node;

use listening::session;
use network::service;

pub use network::OwnDeviceStatus;
pub use node::{Event, JournalEntry, JournalKind, NetDiagnostics, Node, PeerStatus};
pub use service::Service;

pub(crate) use mixtape_core::now_ms;
