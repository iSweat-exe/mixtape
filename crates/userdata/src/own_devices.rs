//! What this device remembers of its likes, followed podcasts and settings in order to agree
//! with the person's other devices: when each was changed, and what was taken away.
//!
//! The lists themselves stay in their own files. Losing this one loses nothing of them.

use std::path::PathBuf;

use mixtape_share::personal::Ledger;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    /// When this device was paired, in seconds since the Unix epoch.
    paired_at: u64,
    items: Ledger,
}

#[derive(Debug, Default)]
pub struct OwnDevices {
    path: Option<PathBuf>,
    /// Nothing was ever written: what is found now was there before.
    first: bool,
    file: File,
}

impl OwnDevices {
    pub fn load() -> Self {
        Self::load_from(mixtape_core::layout::own_devices_file())
    }

    pub fn load_from(path: Option<PathBuf>) -> Self {
        let file: Option<File> = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok());
        Self { path, first: file.is_none(), file: file.unwrap_or_default() }
    }

    /// This device has just become the person's: what it remembered was about another life.
    pub fn start_over(
        &mut self,
        paired_at: u64,
    ) {
        self.first = true;
        self.file = File { paired_at, items: Ledger::default() };
    }

    pub fn is_first(&self) -> bool {
        self.first
    }

    pub fn paired_at(&self) -> u64 {
        self.file.paired_at
    }

    pub fn items(&self) -> &Ledger {
        &self.file.items
    }

    pub fn items_mut(&mut self) -> &mut Ledger {
        &mut self.file.items
    }

    pub fn save(&mut self) -> Result<(), String> {
        self.first = false;
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(&self.file).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}
