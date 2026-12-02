use crate::{Error, Result};

/// Où ranger un fichier. Les emplacements sont logiques : le bureau les place dans
/// les dossiers du système (voir `mixtape_core::layout`), le navigateur dans son
/// propre stockage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Location {
    /// Réglages et préférences.
    Config,
    /// Données de l'utilisateur : playlists, reprise de lecture.
    Data,
    /// Caches, effaçables sans perte.
    Cache,
    /// Données propres à cette machine.
    LocalData,
}

impl Location {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Data => "data",
            Self::Cache => "cache",
            Self::LocalData => "local",
        }
    }
}

/// Fichiers de l'application, nommés par un chemin relatif à `/` (`playlists/a.json`)
/// sous un [`Location`]. Les écritures sont atomiques : jamais de fichier à moitié écrit.
pub trait Storage: Send + Sync {
    /// Contenu du fichier, ou `None` s'il n'existe pas.
    fn read(
        &self,
        location: Location,
        name: &str,
    ) -> Result<Option<Vec<u8>>>;

    /// Crée ou remplace le fichier (et ses dossiers).
    fn write(
        &self,
        location: Location,
        name: &str,
        data: &[u8],
    ) -> Result<()>;

    /// Supprime le fichier ; s'il n'existe pas, ce n'est pas une erreur.
    fn remove(
        &self,
        location: Location,
        name: &str,
    ) -> Result<()>;

    /// Noms (sans le dossier) des entrées directement sous `dir` (`""` : la racine).
    /// Dossier absent : liste vide. Ordre non spécifié.
    fn list(
        &self,
        location: Location,
        dir: &str,
    ) -> Result<Vec<String>>;
}

/// Refuse tout nom qui sortirait de l'emplacement ou ne serait pas portable.
pub fn validate_name(name: &str) -> Result<()> {
    let bad = name.is_empty()
        || name.starts_with('/')
        || name.contains('\\')
        || name.contains(':')
        || name.split('/').any(|part| part.is_empty() || part == "." || part == "..");
    if bad { Err(Error::InvalidName(name.to_owned())) } else { Ok(()) }
}

/// Même règle pour un dossier, où la racine (`""`) est permise.
pub(crate) fn validate_dir(dir: &str) -> Result<()> {
    if dir.is_empty() { Ok(()) } else { validate_name(dir) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_location() {
        for ok in ["a.json", "playlists/a.json", "a b/é.toml"] {
            assert!(validate_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", "/a", "../a", "a/../b", "a//b", "a/", ".", "a\\b", "C:/a"] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
    }
}
