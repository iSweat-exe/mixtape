//! Installing `yt-dlp`, the external fallback for tracks without a direct stream.
//!
//! `yt-dlp` is never bundled: when it is missing, the application offers it to the user,
//! who accepts or not. Once accepted, the official binary is downloaded from the
//! project's published releases, verified (SHA-256, with the `SHA2-256SUMS` file published
//! alongside), then stored in the application's data folder, without administrator rights
//! and without touching the system. [`crate::stream`] looks for this copy first, then the
//! `PATH`.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// Latest version published by the project.
const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";

/// Progress of a download, readable from the UI.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

/// Name of the binary published for this machine, if there is one.
pub fn asset_name() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("yt-dlp.exe"),
        ("macos", _) => Some("yt-dlp_macos"),
        ("linux", "x86_64") => Some("yt-dlp_linux"),
        ("linux", "aarch64") => Some("yt-dlp_linux_aarch64"),
        _ => None,
    }
}

/// Can `yt-dlp` be installed automatically on this machine?
pub fn can_install() -> bool {
    asset_name().is_some() && install_dir().is_some()
}

/// Folder where the application stores its external tools (`.../mixtape/bin`).
pub fn install_dir() -> Option<PathBuf> {
    mixtape_core::layout::tools_dir()
}

/// Path of the local copy, whether or not it exists.
pub fn local_path() -> Option<PathBuf> {
    let name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    install_dir().map(|d| d.join(name))
}

/// Hash announced for `asset` in a `SHA2-256SUMS` file
/// (lines `hash  name`, the name possibly preceded by `*`).
pub fn expected_hash(
    sums: &str,
    asset: &str,
) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');
        (name == asset && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        // No global limit (a file of about twenty MB), but a silent server
        // ends in an error.
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into()
}

/// Downloads, verifies and stores `yt-dlp`. Blocking; cancellable via
/// `progress.cancel`. Returns the path of the local copy.
pub fn install(progress: &Progress) -> Result<PathBuf, String> {
    let asset = asset_name().ok_or("no yt-dlp binary published for this machine")?;
    let target = local_path().ok_or("data folder not found")?;
    let dir = target.parent().ok_or("data folder not found")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let agent = agent();

    // Expected hash, before downloading anything.
    let sums = agent
        .get(&format!("{RELEASES}/SHA2-256SUMS"))
        .call()
        .map_err(|e| format!("yt-dlp hashes: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let expected = expected_hash(&sums, asset).ok_or("yt-dlp hash not found")?;

    let mut response = agent
        .get(&format!("{RELEASES}/{asset}"))
        .call()
        .map_err(|e| format!("yt-dlp download: {e}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    progress.total.store(total, Ordering::SeqCst);

    let partial = target.with_extension("part");
    let mut file = std::fs::File::create(&partial).map_err(|e| e.to_string())?;
    let mut reader = response.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let downloaded = loop {
        if progress.cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&partial);
            return Err("cancelled".into());
        }
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&partial);
                return Err(e.to_string());
            }
        };
        if n == 0 {
            break Ok(());
        }
        hasher.update(&buf[..n]);
        if let Err(e) = file.write_all(&buf[..n]) {
            break Err(e.to_string());
        }
        progress.done.fetch_add(n as u64, Ordering::SeqCst);
    };
    let finished = downloaded.and_then(|()| file.flush().map_err(|e| e.to_string()));
    drop(file);
    if let Err(e) = finished {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    let digest: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if digest != expected {
        let _ = std::fs::remove_file(&partial);
        return Err("SHA-256 hash mismatch: file refused".into());
    }
    make_executable(&partial)?;
    std::fs::rename(&partial, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn make_executable(_: &std::path::Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_hash_of_an_asset() {
        let h1 = "a".repeat(64);
        let h2 = "B".repeat(64);
        let sums = format!("{h1}  yt-dlp\n{h2} *yt-dlp.exe\nshort  yt-dlp_macos\n");
        assert_eq!(expected_hash(&sums, "yt-dlp"), Some(h1));
        assert_eq!(
            expected_hash(&sums, "yt-dlp.exe"),
            Some("b".repeat(64)),
            "case normalized, `*` ignored"
        );
        assert_eq!(expected_hash(&sums, "yt-dlp_macos"), None, "hash too short");
        assert_eq!(expected_hash(&sums, "absent"), None);
    }

    #[test]
    fn local_copy_lives_in_the_app_data_dir() {
        let path = local_path().expect("data folder");
        assert!(path.ends_with(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }));
        assert!(path.parent().is_some_and(|p| p.ends_with("bin")));
    }
}
