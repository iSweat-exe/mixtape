//! Mixtape's domain model, independent of the UI, the network and services.
//!
//! This crate only holds our own types: no Loro or iroh type enters it, so those
//! choices stay reversible.

pub mod feed;
pub mod layout;
pub mod player;
pub mod queue;
pub mod signed;
pub mod track;
pub mod version;

pub use player::{Playback, PlayerState};
pub use queue::{Queue, RepeatMode};
pub use track::{ParseProviderIdError, ProviderId, TrackMeta, TrackRef};

/// Writes a file in one go: a temporary sibling file, then a rename, so an interruption
/// never leaves a truncated file behind.
pub fn atomic_write(
    path: &std::path::Path,
    bytes: &[u8],
) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Wall-clock time in milliseconds since the Unix epoch (0 if the clock is before 1970).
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
        let path = dir.join("settings.toml");
        atomic_write(&path, b"one").unwrap();
        atomic_write(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let names: Vec<_> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(names.len(), 1, "no leftover temporary file: {names:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
