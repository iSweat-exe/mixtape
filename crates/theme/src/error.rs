use std::path::PathBuf;

use crate::file::SCHEMA_VERSION;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ThemeError {
    #[error("invalid theme file: {0}")]
    Parse(String),
    #[error("unsupported schema version {found} (maximum: {SCHEMA_VERSION})")]
    UnsupportedSchema { found: u32 },
    #[error("invalid theme id {0:?}: lowercase letters, digits and hyphens only")]
    InvalidId(String),
    #[error("the id {0:?} is reserved for a theme shipped with the app")]
    Reserved(String),
    #[error("the id {id:?} is already used by {}", other.display())]
    Duplicate { id: String, other: PathBuf },
    #[error("unknown theme: {0:?}")]
    Unknown(String),
    #[error("circular inheritance: {}", .0.join(" → "))]
    Cycle(Vec<String>),
    #[error("missing tokens: {}", .0.join(", "))]
    Missing(Vec<String>),
    #[error("cannot read: {0}")]
    Io(String),
}

/// Error attached to a user theme file, to display in the settings.
#[derive(Debug, Clone, PartialEq)]
pub struct FileError {
    pub path: PathBuf,
    pub error: ThemeError,
}
