//! Ce que la plateforme fournit à l'application : où ranger des fichiers, où garder
//! des secrets, comment parler HTTP.
//!
//! Le reste du code ne touche ni `std::fs`, ni `keyring`, ni `ureq` pour ces
//! trois besoins : il passe par les traits [`Storage`], [`SecretStore`] et [`Http`].
//! Le bureau les réalise avec le système de fichiers, le trousseau de l'OS et
//! `ureq` ; le navigateur avec `localStorage` et `fetch`. Un [`Platform`] les
//! réunit, et [`current`] donne celui de la cible compilée.
//!
//! Pas encore couverts : l'audio, les tâches d'arrière-plan, le temps. Ils
//! viendront avec le portage du moteur audio.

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

/// Les services de la plateforme, prêts à être passés ou installés globalement.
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
    /// Tout en mémoire, sans réseau : pour les tests.
    pub fn in_memory() -> Self {
        Self {
            storage: Arc::new(MemoryStorage::default()),
            secrets: Arc::new(MemorySecrets::default()),
            http: Arc::new(UnavailableHttp),
        }
    }

    /// La plateforme de la cible compilée.
    pub fn system() -> Self {
        #[cfg(not(target_family = "wasm"))]
        {
            Self {
                storage: Arc::new(FsStorage::default()),
                secrets: Arc::new(KeyringSecrets),
                http: Arc::new(UreqHttp::default()),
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

/// Installe la plateforme du processus. À appeler au démarrage, avant [`current`] ;
/// renvoie la plateforme refusée si une autre est déjà en place.
pub fn install(platform: Platform) -> std::result::Result<(), Platform> {
    CURRENT.set(platform)
}

/// La plateforme du processus : celle qu'on a installée, sinon [`Platform::system`].
pub fn current() -> &'static Platform {
    CURRENT.get_or_init(Platform::system)
}
