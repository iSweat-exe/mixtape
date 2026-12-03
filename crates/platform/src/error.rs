pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// File name rejected (absolute, `..`, foreign separator...).
    #[error("invalid name: {0}")]
    InvalidName(String),
    /// This service does not exist on this platform or at this moment.
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// Storage error (disk, browser quota...).
    #[error("storage: {0}")]
    Storage(String),
    /// Secret store error.
    #[error("secret store: {0}")]
    Secrets(String),
    /// Network failure (no response). An HTTP error status is not one.
    #[error("network: {0}")]
    Network(String),
}
