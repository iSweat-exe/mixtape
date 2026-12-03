//! The Mixtape application, without an entry point: state, screens, playback bar,
//! dialogs and the component workshop.
//!
//! This crate is the part of the application that a browser will share with the
//! desktop. The native binary (`crates/app-desktop`) only adds what makes sense on
//! a desktop: command-line arguments, the on-disk log, the sign-in subprocess. It
//! calls into here through [`launch`].
//!
//! ```text
//! mixtape (bin, desktop)     web (wasm)
//!        │  └─ mixtape-desktop     │
//!        └──────────┬──────────────┘
//!               mixtape-app        ← here: screens and state
//!        ┌────────┬─┴──────┬─────────────┐
//!   mixtape-userdata  mixtape-lyrics  mixtape-ui  providers, audio, sync
//! ```
//!
//! # Organisation
//!
//! - `shell`: the window (`AppShell`), its screens, its overlays, P2P;
//! - `views`: dialogs and the fullscreen player, shared with the workshop;
//! - `dev`: the component workshop (`mixtape --workshop`);
//! - `demo`: sample content for the mockup;
//! - `native`: the seam to `mixtape-desktop`.
#![allow(
    clippy::too_many_lines,
    reason = "GPUI rendering is a declarative sequence of elements: the length of a view does not measure its complexity"
)]

mod demo;
mod dev;
mod native;
mod profile_picker;
mod providers;
mod shell;
mod views;

pub mod launch;

// Path shortcuts: interface code writes `crate::settings`, `crate::lyrics`…
// wherever the module actually lives.
pub(crate) use dev::{workshop, workshop_gallery};
pub(crate) use mixtape_lyrics as lyrics;
pub(crate) use mixtape_userdata::{artwork, avatars, library, likes, resume, settings};
pub(crate) use native::{discord, lastfm, notify, system, update};
pub(crate) use views::{dialogs, fullscreen};
