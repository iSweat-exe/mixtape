//! Modèle de domaine de Mixtape, indépendant de l'interface, du réseau et des services.
//!
//! Ce crate ne contient que nos propres types : aucun type GPUI, Loro ou iroh n'y entre,
//! pour que ces choix restent réversibles.

pub mod player;
pub mod queue;
pub mod track;

pub use player::{Playback, PlayerState};
pub use queue::{Queue, RepeatMode};
pub use track::{ParseProviderIdError, ProviderId, TrackMeta, TrackRef};

/// Écrit un fichier d'un coup : fichier temporaire voisin puis renommage, pour
/// qu'une coupure en plein milieu ne laisse jamais un fichier tronqué.
pub fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Horloge murale en millisecondes depuis l'époque Unix (0 si l'horloge est avant 1970).
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::atomic_write;

    #[test]
    fn atomic_write_replaces_without_leftovers() {
        let dir = std::env::temp_dir().join(format!("mixtape-core-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("réglages.toml");
        atomic_write(&path, b"un").unwrap();
        atomic_write(&path, b"deux").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"deux");
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(
            names.len(),
            1,
            "pas de fichier temporaire oublié : {names:?}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
