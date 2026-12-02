//! Réalisations pour le navigateur.

mod fetch;
mod local;

pub use fetch::FetchHttp;
pub use local::{LocalStorageSecrets, LocalStorageStorage};
