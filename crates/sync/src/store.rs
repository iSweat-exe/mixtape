//! Copie locale complète de chaque playlist partagée.
//!
//! Un fichier JSON par playlist, qui contient les messages signés tels qu'ils
//! ont été reçus (journal des membres et mises à jour) : c'est ce qu'il faut
//! pour reconstruire le document et pour servir le rattrapage aux autres pairs.
//! L'écriture passe par un fichier temporaire renommé, pour ne jamais laisser
//! un fichier à moitié écrit.

use std::fs;
use std::path::{Path, PathBuf};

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

    pub fn dir(&self) -> &Path {
        &self.dir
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
        let path = self.path(pl.id());
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(&stored)?)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Charge toutes les playlists ; un fichier illisible est ignoré (et gardé
    /// sur le disque, pour ne rien perdre).
    pub fn load_all(&self, me: &Identity) -> Vec<(SharedPlaylist, Vec<EndpointAddr>)> {
        let Ok(read) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        read.filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter(|e| e.file_name() != SOCIAL)
            .filter_map(|e| {
                let bytes = fs::read(e.path()).ok()?;
                let s: StoredPlaylist = serde_json::from_slice(&bytes).ok()?;
                let pl = SharedPlaylist::from_parts(s.id, me.clone(), s.acl, s.updates).ok()?;
                Some((pl, s.hints))
            })
            .collect()
    }

    /// Journal social local (écoutes faites ensemble, amis retirés).
    pub fn load_social(&self) -> crate::social::SocialLog {
        fs::read(self.dir.join(SOCIAL))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save_social(&self, log: &crate::social::SocialLog) -> Result<()> {
        let path = self.dir.join(SOCIAL);
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(log)?)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn remove(&self, id: &PlaylistId) -> Result<()> {
        match fs::remove_file(self.path(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}
