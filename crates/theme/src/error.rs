use std::path::PathBuf;

use crate::file::SCHEMA_VERSION;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ThemeError {
    #[error("fichier de thème invalide : {0}")]
    Parse(String),
    #[error("version de schéma {found} non prise en charge (maximum : {SCHEMA_VERSION})")]
    UnsupportedSchema { found: u32 },
    #[error(
        "identifiant de thème invalide {0:?} : lettres minuscules, chiffres et tirets uniquement"
    )]
    InvalidId(String),
    #[error("l'identifiant {0:?} est réservé à un thème livré avec l'application")]
    Reserved(String),
    #[error("l'identifiant {id:?} est déjà utilisé par {}", other.display())]
    Duplicate { id: String, other: PathBuf },
    #[error("thème inconnu : {0:?}")]
    Unknown(String),
    #[error("héritage circulaire : {}", .0.join(" → "))]
    Cycle(Vec<String>),
    #[error("jetons manquants : {}", .0.join(", "))]
    Missing(Vec<String>),
    #[error("lecture impossible : {0}")]
    Io(String),
}

/// Erreur rattachée à un fichier de thème utilisateur, à afficher dans les réglages.
#[derive(Debug, Clone, PartialEq)]
pub struct FileError {
    pub path: PathBuf,
    pub error: ThemeError,
}
