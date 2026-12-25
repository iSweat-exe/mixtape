//! Full local copy of each shared playlist.
//!
//! One JSON file per playlist, holding the signed messages as they were received
//! (member log and updates). That is what is needed to rebuild the document and
//! to serve catch-up to other peers. Writes go through a temporary file that is
//! then renamed, so a half-written file is never left behind.

use std::fs;
use std::path::PathBuf;

use iroh_base::EndpointAddr;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::acl::{AclEntry, PlaylistId};
use crate::keys::Identity;
use crate::playlist::SharedPlaylist;
use crate::update::SignedUpdate;

/// Social log file, next to the playlists (ignored by `load_all`).
const SOCIAL: &str = "social.json";
/// The person's other devices. Not a `.json` file: it belongs to this device, and pairing
/// hands the `.json` files over.
const OWN_DEVICES: &str = "own-devices";

/// Another device of the same person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnDevice {
    pub addr: EndpointAddr,
    /// Its operating system; empty as long as it was never reached.
    #[serde(default)]
    pub system: String,
    /// Last complete exchange, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub synced_at_ms: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredPlaylist {
    version: u32,
    id: PlaylistId,
    acl: Vec<AclEntry>,
    updates: Vec<SignedUpdate>,
    /// Latest known peer addresses (invitation link, past connections).
    #[serde(default)]
    hints: Vec<EndpointAddr>,
}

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

    /// Default directory: `<app data>/mixtape/playlists`.
    pub fn default_dir() -> Option<PathBuf> {
        mixtape_core::layout::playlists_dir()
    }

    fn path(
        &self,
        id: &PlaylistId,
    ) -> PathBuf {
        self.dir.join(format!("{}.json", id.file_stem()))
    }

    pub fn save(
        &self,
        pl: &SharedPlaylist,
        hints: &[EndpointAddr],
    ) -> Result<()> {
        let stored = StoredPlaylist {
            version: 1,
            id: *pl.id(),
            acl: pl.acl_entries().cloned().collect(),
            updates: pl.updates().cloned().collect(),
            hints: hints.to_vec(),
        };
        Ok(atomic_write(&self.path(pl.id()), &serde_json::to_vec(&stored)?)?)
    }

    /// Loads all playlists. An unreadable file is renamed to `.corrupt` (kept so
    /// nothing is lost, and never overwritten afterwards); its name is returned
    /// for the log.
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

    /// Local social log (listens done together, removed friends). If unreadable,
    /// it is set aside as `.corrupt` so the next write does not overwrite it.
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

    pub fn save_social(
        &self,
        log: &crate::social::SocialLog,
    ) -> Result<()> {
        Ok(atomic_write(&self.dir.join(SOCIAL), &serde_json::to_vec(log)?)?)
    }

    pub fn load_own_devices(&self) -> Vec<OwnDevice> {
        // Unreadable: the devices are met again, through a playlist or a pairing.
        fs::read(self.dir.join(OWN_DEVICES))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save_own_devices(
        &self,
        devices: &[OwnDevice],
    ) -> Result<()> {
        Ok(atomic_write(&self.dir.join(OWN_DEVICES), &serde_json::to_vec(devices)?)?)
    }

    /// Adds the device whose address card this is (see `Node::address_card`).
    pub fn add_own_device(
        &self,
        card: &str,
    ) -> Result<()> {
        let addr: EndpointAddr = serde_json::from_str(card)?;
        let mut devices = self.load_own_devices();
        devices.retain(|d| d.addr.id != addr.id);
        devices.insert(0, OwnDevice { addr, system: String::new(), synced_at_ms: None });
        self.save_own_devices(&devices)
    }

    pub fn remove(
        &self,
        id: &PlaylistId,
    ) -> Result<()> {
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
        fs::write(dir.path().join("abc.json"), b"{not json").unwrap();
        fs::write(dir.path().join(SOCIAL), b"[1, 2").unwrap();
        let (loaded, bad) = store.load_all(&Identity::generate());
        assert!(loaded.is_empty());
        assert_eq!(bad, ["abc.json"]);
        assert!(dir.path().join("abc.json.corrupt").exists());
        // Unreadable social log: set aside, the next write does not overwrite it.
        assert!(store.load_social().listens.is_empty());
        assert!(dir.path().join("social.json.corrupt").exists());
        store.save_social(&Default::default()).unwrap();
        assert_eq!(fs::read(dir.path().join("social.json.corrupt")).unwrap(), b"[1, 2");
    }
}
