//! What the platform provides to the application: where to store files, where to
//! keep secrets, how to speak HTTP.
//!
//! The rest of the code touches neither `std::fs`, `keyring` nor `ureq` for these
//! three needs: it goes through the [`Storage`], [`SecretStore`] and [`Http`]
//! traits. Desktop implements them with the file system, the OS keychain and
//! `ureq`; the browser with `localStorage` and `fetch`. A [`Platform`] bundles
//! them, and [`current`] returns the one for the compiled target.
//!
//! Not covered yet: audio, background tasks, time. They will come with the port
//! of the audio engine.

mod error;
mod http;
mod memory;
mod secrets;
mod storage;

#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(target_family = "wasm")]
mod web;

use std::sync::{Arc, OnceLock};

pub use error::{Error, Result};
pub use http::{Http, Method, Request, Response, percent_encode};
pub use memory::{MemorySecrets, MemoryStorage, UnavailableHttp};
pub use secrets::SecretStore;
pub use storage::{Location, Storage, validate_name};

#[cfg(not(target_family = "wasm"))]
pub use native::{FsStorage, KeyringSecrets, UreqHttp};
#[cfg(target_family = "wasm")]
pub use web::{FetchHttp, LocalStorageSecrets, LocalStorageStorage};

/// The platform services, ready to be passed around or installed globally.
#[derive(Clone)]
pub struct Platform {
    pub storage: Arc<dyn Storage>,
    pub secrets: Arc<dyn SecretStore>,
    pub http: Arc<dyn Http>,
}

impl std::fmt::Debug for Platform {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Platform").finish_non_exhaustive()
    }
}

impl Platform {
    /// All in memory, no network: for tests.
    pub fn in_memory() -> Self {
        Self {
            storage: Arc::new(MemoryStorage::default()),
            secrets: Arc::new(MemorySecrets::default()),
            http: Arc::new(UnavailableHttp),
        }
    }

    /// The platform for the compiled target.
    pub fn system() -> Self {
        #[cfg(not(target_family = "wasm"))]
        {
            Self {
                storage: Arc::new(FsStorage::default()),
                secrets: Arc::new(KeyringSecrets),
                http: Arc::new(UreqHttp),
            }
        }
        #[cfg(target_family = "wasm")]
        {
            Self {
                storage: Arc::new(LocalStorageStorage::default()),
                secrets: Arc::new(LocalStorageSecrets),
                http: Arc::new(FetchHttp),
            }
        }
    }
}

static CURRENT: OnceLock<Platform> = OnceLock::new();

/// Installs the process platform. Call at startup, before [`current`]; returns the
/// rejected platform if another one is already in place.
pub fn install(platform: Platform) -> std::result::Result<(), Platform> {
    CURRENT.set(platform)
}

/// The process platform: the installed one, otherwise [`Platform::system`].
pub fn current() -> &'static Platform {
    CURRENT.get_or_init(Platform::system)
}
