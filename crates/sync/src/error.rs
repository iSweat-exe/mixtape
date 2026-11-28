use thiserror::Error;

/// Erreurs du partage. Les messages restent techniques : l'interface affiche
/// ses propres textes traduits selon la variante.
#[derive(Debug, Error)]
pub enum Error {
    #[error("coffre de l'OS : {0}")]
    KeyStore(String),
    #[error("signature invalide")]
    BadSignature,
    #[error("invitation invalide : {0}")]
    BadInvite(String),
    #[error("invitation expirée")]
    InviteExpired,
    #[error("droits insuffisants : {0}")]
    Forbidden(&'static str),
    #[error("playlist inconnue")]
    UnknownPlaylist,
    #[error("position hors de la liste")]
    OutOfRange,
    #[error("document Loro : {0}")]
    Loro(String),
    #[error("réseau : {0}")]
    Network(String),
    #[error("configuration réseau : {0}")]
    Config(String),
    #[error("protocole : {0}")]
    Protocol(String),
    #[error("stockage : {0}")]
    Io(#[from] std::io::Error),
    #[error("encodage : {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<loro::LoroError> for Error {
    fn from(e: loro::LoroError) -> Self {
        Error::Loro(e.to_string())
    }
}
