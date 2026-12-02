use std::io::ErrorKind;
use std::path::PathBuf;

use mixtape_core::layout;

use crate::storage::{Location, Storage, validate_dir, validate_name};
use crate::{Error, Result};

/// Fichiers dans les dossiers du système. Les emplacements viennent de
/// `mixtape_core::layout`, l'unique source de vérité des chemins ; un test peut
/// les remplacer par un dossier temporaire avec [`FsStorage::rooted_at`].
#[derive(Debug, Default, Clone)]
pub struct FsStorage {
    root: Option<PathBuf>,
}

impl FsStorage {
    /// Tous les emplacements sous un seul dossier (`<racine>/config`, `<racine>/data`…).
    pub fn rooted_at(root: impl Into<PathBuf>) -> Self {
        Self { root: Some(root.into()) }
    }

    fn base(
        &self,
        location: Location,
    ) -> Result<PathBuf> {
        if let Some(root) = &self.root {
            return Ok(root.join(location.as_str()));
        }
        match location {
            Location::Config => layout::config_dir(),
            Location::Data => layout::data_dir(),
            Location::Cache => layout::cache_dir(),
            Location::LocalData => layout::local_data_dir(),
        }
        .ok_or_else(|| Error::Unavailable(format!("dossier {} introuvable", location.as_str())))
    }

    fn path(
        &self,
        location: Location,
        name: &str,
    ) -> Result<PathBuf> {
        validate_name(name)?;
        Ok(name.split('/').fold(self.base(location)?, |p, part| p.join(part)))
    }
}

fn io(e: std::io::Error) -> Error {
    Error::Storage(e.to_string())
}

impl Storage for FsStorage {
    fn read(
        &self,
        location: Location,
        name: &str,
    ) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.path(location, name)?) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io(e)),
        }
    }

    /// Écrit d'abord un fichier temporaire voisin, puis le renomme.
    fn write(
        &self,
        location: Location,
        name: &str,
        data: &[u8],
    ) -> Result<()> {
        let path = self.path(location, name)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let tmp = path.with_extension("part");
        std::fs::write(&tmp, data).map_err(io)?;
        std::fs::rename(&tmp, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            io(e)
        })
    }

    fn remove(
        &self,
        location: Location,
        name: &str,
    ) -> Result<()> {
        match std::fs::remove_file(self.path(location, name)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io(e)),
        }
    }

    fn list(
        &self,
        location: Location,
        dir: &str,
    ) -> Result<Vec<String>> {
        validate_dir(dir)?;
        let path = if dir.is_empty() {
            self.base(location)?
        } else {
            dir.split('/').fold(self.base(location)?, |p, part| p.join(part))
        };
        let entries = match std::fs::read_dir(path) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(e)),
        };
        Ok(entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn writes_atomically_under_the_root() {
        let dir = std::env::temp_dir().join(format!("mixtape-fs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = FsStorage::rooted_at(&dir);

        assert_eq!(s.read(Location::Data, "resume.json").unwrap(), None);
        s.write(Location::Data, "playlists/a.json", b"{}").unwrap();
        assert_eq!(s.read(Location::Data, "playlists/a.json").unwrap().unwrap(), b"{}");
        assert!(dir.join("data").join("playlists").join("a.json").is_file());
        assert!(!dir.join("data").join("playlists").join("a.part").exists());
        assert_eq!(s.list(Location::Data, "playlists").unwrap(), ["a.json"]);
        assert!(s.list(Location::Data, "absent").unwrap().is_empty());

        s.remove(Location::Data, "playlists/a.json").unwrap();
        s.remove(Location::Data, "playlists/a.json").unwrap();
        assert_eq!(s.read(Location::Data, "playlists/a.json").unwrap(), None);
        assert!(s.read(Location::Data, "../escape").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
