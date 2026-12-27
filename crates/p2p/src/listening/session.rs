//! Synchronized listening and social, node side.
//!
//! - The host creates a gossip topic and broadcasts the playback state (a 2 s heartbeat,
//!   and on each change). It applies votes and passes the guests' other commands to the
//!   application, if their rights allow it.
//! - A guest joins the topic through the host's device (address from the link or the
//!   invitation), announces its presence with its capability, and measures the clock offset
//!   from the host with pings (keeping the sample with the smallest RTT).
//! - Each participant checks the signature of every message and the capability of every
//!   guest: a peer that was not invited is ignored by everyone.

mod clock;
mod controls;
mod handler;
mod lifecycle;
mod state;
mod transport;

pub(crate) use state::ListenState;
