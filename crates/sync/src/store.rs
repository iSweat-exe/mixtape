//! Copie locale complète de chaque playlist partagée.
//!
//! Un fichier JSON par playlist, qui contient les messages signés tels qu'ils
//! ont été reçus (journal des membres et mises à jour) : c'est ce qu'il faut
//! pour reconstruire le document et pour servir le rattrapage aux autres pairs.
//! L'écriture passe par un fichier temporaire renommé, pour ne jamais laisser
//! un fichier à moitié écrit.

use std::fs;
use std::path::PathBuf;

use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::acl::{AclEntry, PlaylistId};
use crate::keys::Identity;
use crate::playlist::SharedPlaylist;
use crate::update::SignedUpdate;

/// Fichier du journal social, à côté des playlists (ignoré par `load_all`).
const SOCIAL: &str = "social.json";

#[derive(Debug, Serialize, Deserialize)]
struct StoredPlaylist {
    version: u32,
    id: PlaylistId,
    acl: Vec<AclEntry>,
    updates: Vec<SignedUpdate>,
    /// Dernières adresses connues des pairs (lien d'invitation, connexions passées).
    #[serde(default)]
    hints: Vec<EndpointAddr>,
}

/// Écrit par un fichier temporaire renommé : jamais de fichier à moitié écrit.
use mixtape_core::atomic_write;

#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    /// Dossier par défaut : `<données de l'app>/mixtape/playlists`.
    pub fn default_dir() -> Option<PathBuf> {
        dirs::data_dir().map(|d| d.join("mixtape").join("playlists"))
    }

    fn path(&self, id: &PlaylistId) -> PathBuf {
        self.dir.join(format!("{}.json", id.file_stem()))
    }

    pub fn save(&self, pl: &SharedPlaylist, hints: &[EndpointAddr]) -> Result<()> {
        let stored = StoredPlaylist {
            version: 1,
            id: *pl.id(),
            acl: pl.acl_entries().cloned().collect(),
            updates: pl.updates().cloned().collect(),
            hints: hints.to_vec(),
        };
        Ok(atomic_write(
            &self.path(pl.id()),
            &serde_json::to_vec(&stored)?,
        )?)
    }

    /// Charge toutes les playlists. Un fichier illisible est renommé en
    /// `.corrupt` (gardé pour ne rien perdre, et jamais écrasé ensuite) ;
    /// son nom est renvoyé pour le journal.
    pub fn load_all(
        &self,
        me: &Identity,
    ) -> (Vec<(SharedPlaylist, Vec<EndpointAddr>)>, Vec<String>) {
        let Ok(read) = fs::read_dir(&self.dir) else {
            return (Vec::new(), Vec::new());
        };
        let mut out = Vec::new();
        let mut bad = Vec::new();
        for e in read.filter_map(|e| e.ok()) {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "json") || e.file_name() == SOCIAL {
                continue;
            }
            let parsed = fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<StoredPlaylist>(&b).ok())
                .and_then(|s| {
                    let pl = SharedPlaylist::from_parts(s.id, me.clone(), s.acl, s.updates).ok()?;
                    Some((pl, s.hints))
                });
            match parsed {
                Some(p) => out.push(p),
                None => {
                    bad.push(e.file_name().to_string_lossy().into_owned());
                    let _ = fs::rename(&path, path.with_extension("json.corrupt"));
                }
            }
        }
        (out, bad)
    }

    /// Journal social local (écoutes faites ensemble, amis retirés). Illisible :
    /// mis de côté en `.corrupt`, pour que la prochaine écriture ne l'écrase pas.
    pub fn load_social(&self) -> crate::social::SocialLog {
        let path = self.dir.join(SOCIAL);
        let Ok(bytes) = fs::read(&path) else {
            return Default::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = fs::rename(&path, path.with_extension("json.corrupt"));
            Default::default()
        })
    }

    pub fn save_social(&self, log: &crate::social::SocialLog) -> Result<()> {
        Ok(atomic_write(
            &self.dir.join(SOCIAL),
            &serde_json::to_vec(log)?,
        )?)
    }

    pub fn remove(&self, id: &PlaylistId) -> Result<()> {
        match fs::remove_file(self.path(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_files_are_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        fs::write(dir.path().join("abc.json"), b"{pas du json").unwrap();
        fs::write(dir.path().join(SOCIAL), b"[1, 2").unwrap();
        let (loaded, bad) = store.load_all(&Identity::generate());
        assert!(loaded.is_empty());
        assert_eq!(bad, ["abc.json"]);
        assert!(dir.path().join("abc.json.corrupt").exists());
        // Journal social illisible : mis de côté, l'écriture suivante ne l'écrase pas.
        assert!(store.load_social().listens.is_empty());
        assert!(dir.path().join("social.json.corrupt").exists());
        store.save_social(&Default::default()).unwrap();
        assert_eq!(
            fs::read(dir.path().join("social.json.corrupt")).unwrap(),
            b"[1, 2"
        );
    }
}
