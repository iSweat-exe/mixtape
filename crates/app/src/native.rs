//! The only seam between the interface and the desktop services.
//!
//! Discord, system notifications and updates have no browser equivalent. The rest of
//! this crate reaches them through `crate::discord`, `crate::notify` and `crate::update`,
//! never through `mixtape_desktop` directly: when the web target arrives, this is the
//! place, and the only one, to plug in empty implementations under
//! `cfg(target_family = "wasm")`.

pub(crate) use mixtape_desktop::{discord, lastfm, notify, system, update};
