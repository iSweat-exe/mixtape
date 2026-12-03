//! Discord Rich Presence: shows what we are listening to on the Discord profile.
//!
//! No SDK: we speak Discord's IPC protocol (named pipe or local socket), with no account
//! or token. The user's Discord client does the rest.
//!
//! - [`compose`]: current track + user choices → [`Activity`] (pure, tested);
//! - `wire`: frames and the `SET_ACTIVITY` command;
//! - `transport`: finds Discord's pipe or socket;
//! - `worker`: the thread that connects, reconnects and spaces out updates.
//!
//! The Discord application ID (developer portal) is fixed at compile time by the
//! `MIXTAPE_DISCORD_APP_ID` environment variable. The images `mixtape`, `pause`, `spotify`,
//! `ytmusic`, `soundcloud`… are declared there under "Rich Presence › Art Assets".

mod activity;
mod compose;
mod transport;
mod wire;
mod worker;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use activity::Activity;
pub use compose::{Facts, Texts, compose};
use worker::{Shared, lock};

const APPLICATION_ID: Option<&str> = option_env!("MIXTAPE_DISCORD_APP_ID");

/// Handle to the Discord thread. Without an application ID it does nothing.
#[derive(Debug)]
pub struct Presence {
    shared: Option<Arc<Shared>>,
}

impl Presence {
    pub fn start() -> Self {
        // The compile-time value comes first; the environment variable is for development.
        let runtime = std::env::var("MIXTAPE_DISCORD_APP_ID").ok();
        // A missing secret yields an empty variable at compile time: ignore it.
        let compiled = APPLICATION_ID.filter(|id| !id.trim().is_empty());
        Self::with_application_id(compiled.or(runtime.as_deref()))
    }

    fn with_application_id(id: Option<&str>) -> Self {
        let valid = id
            .map(str::trim)
            .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
        let Some(id) = valid else {
            tracing::info!("Discord RPC disabled: no application ID at compile time");
            return Self { shared: None };
        };
        let shared = Arc::new(Shared::new());
        let (worker, id) = (shared.clone(), id.to_owned());
        let spawned = std::thread::Builder::new()
            .name("mixtape-discord".into())
            .spawn(move || worker::run(&worker, &id));
        match spawned {
            Ok(_) => Self { shared: Some(shared) },
            Err(e) => {
                tracing::warn!("Discord RPC: cannot start thread: {e}");
                Self { shared: None }
            }
        }
    }

    /// Is an application ID configured?
    pub fn available(&self) -> bool {
        self.shared.is_some()
    }

    /// Sets the activity to show (`None`: nothing). No effect if it is already shown the
    /// same way, so it is safe to call on every tick.
    pub fn set(
        &self,
        activity: Option<Activity>,
    ) {
        let Some(shared) = &self.shared else {
            return;
        };
        if lock(&shared.state).set(activity, Instant::now()) {
            shared.wake.notify_all();
        }
    }

    /// Clears the activity and closes the connection, waiting at most `timeout`.
    pub fn shutdown(
        &self,
        timeout: Duration,
    ) {
        let Some(shared) = &self.shared else {
            return;
        };
        let deadline = Instant::now() + timeout;
        let mut state = lock(&shared.state);
        state.stop = true;
        shared.wake.notify_all();
        while !state.stopped {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = shared
                .wake
                .wait_timeout(state, left)
                .map_or_else(|e| e.into_inner().0, |(guard, _)| guard);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn without_a_valid_application_id_it_stays_inert() {
        for id in [None, Some(""), Some("  "), Some("abc"), Some("12 34")] {
            let presence = Presence::with_application_id(id);
            assert!(!presence.available(), "{id:?}");
            // No effect, no panic.
            presence.set(None);
            presence.shutdown(Duration::from_millis(10));
        }
    }
}
