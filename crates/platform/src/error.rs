pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Nom de fichier refusé (absolu, `..`, séparateur étranger…).
    #[error("nom invalide : {0}")]
    InvalidName(String),
    /// Ce service n'existe pas sur cette plateforme ou à cet instant.
    #[error("indisponible : {0}")]
    Unavailable(String),
    /// Erreur de stockage (disque, quota du navigateur…).
    #[error("stockage : {0}")]
    Storage(String),
    /// Erreur du coffre de secrets.
    #[error("coffre de secrets : {0}")]
    Secrets(String),
    /// Panne réseau (pas de réponse). Un statut HTTP d'erreur n'en est pas une.
    #[error("réseau : {0}")]
    Network(String),
}
