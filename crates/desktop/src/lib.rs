//! Desktop-only services: Discord Rich Presence, system notifications, app updates.
//!
//! They talk to named pipes, D-Bus or an installer process, none of which exist in a
//! browser. The whole crate is therefore empty on wasm, and `mixtape-app` only pulls it
//! in on desktop (see its `native` facade). The web uses stubs instead.
#![cfg(not(target_family = "wasm"))]

pub mod discord;
pub mod notify;
pub mod update;
