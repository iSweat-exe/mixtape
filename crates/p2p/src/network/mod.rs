//! iroh transport: the node, the service with its own runtime, and the node methods
//! that connect the `mixtape-share` model to connections.

mod activity_feed;
pub(crate) mod config;
mod directory;
pub mod node;
mod own_devices;
mod presence;
pub(crate) mod service;

pub use own_devices::OwnDeviceStatus;
