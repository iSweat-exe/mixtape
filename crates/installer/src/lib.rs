//! Mixtape installer: engine (without GPUI, testable on its own) and release tools.
//!
//! - [`payload`]: the signed zip appended to the executable;
//! - [`engine`]: installation, uninstallation, rollback;
//! - [`flow`]: screens, transitions, kind of installation, arguments;
//! - [`paths`]: folder choice and validation, disk space, sizes;
//! - [`i18n`]: installer texts (French, English, Portuguese, Spanish, Russian);
//! - [`release_feed`]: generation of the update feed from GitHub releases.
//!
//! The application's names and paths come from [`mixtape_core::layout`], the source of
//! truth shared with the application.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod engine;
pub mod flow;
pub mod headless;
pub mod i18n;
pub mod paths;
pub mod payload;
pub mod release_feed;

/// Version of this installer: that of the application it carries (SemVer, channel included).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
