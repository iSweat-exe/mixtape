//! Réalisations pour le bureau.

mod fs;
mod http;
mod secrets;

pub use fs::FsStorage;
pub use http::UreqHttp;
pub use secrets::KeyringSecrets;
