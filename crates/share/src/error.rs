use thiserror::Error;

/// Sharing errors. Messages stay technical: the UI shows its own translated
/// texts depending on the variant.
#[derive(Debug, Error)]
pub enum Error {
    #[error("OS keyring: {0}")]
    KeyStore(String),
    #[error("invalid signature")]
    BadSignature,
    #[error("invalid invitation: {0}")]
    BadInvite(String),
    #[error("invitation expired")]
    InviteExpired,
    #[error("insufficient rights: {0}")]
    Forbidden(&'static str),
    #[error("unknown playlist")]
    UnknownPlaylist,
    #[error("position out of the list")]
    OutOfRange,
    #[error("Loro document: {0}")]
    Loro(String),
    #[error("network: {0}")]
    Network(String),
    #[error("network configuration: {0}")]
    Config(String),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("storage: {0}")]
    Io(#[from] std::io::Error),
    #[error("encoding: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<loro::LoroError> for Error {
    fn from(e: loro::LoroError) -> Self {
        Error::Loro(e.to_string())
    }
}
