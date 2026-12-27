//! Installing `yt-dlp`, the external fallback for tracks without a direct stream.
//!
//! `yt-dlp` is never bundled: when it is missing, the application offers it to the user,
//! who accepts or not. Once accepted, the official binary is downloaded from the
//! project's published releases, verified (SHA-256, with the `SHA2-256SUMS` file published
//! alongside), then stored in the application's data folder, without administrator rights
//! and without touching the system. [`crate::stream`] looks for this copy first, then the
//! `PATH`. When this copy no longer finds a track, a newer one is looked for; a `yt-dlp` the
//! user installed is left alone.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

/// Latest version published by the project.
const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
/// Deno runs the JavaScript puzzles of YouTube for yt-dlp.
const RUNTIME_RELEASES: &str = "https://github.com/denoland/deno/releases/latest/download";
/// Time between two searches for a newer `yt-dlp` when tracks do not play.
const RENEW_EVERY: Duration = Duration::from_secs(3600);
/// Oldest Node that yt-dlp accepts.
const OLDEST_NODE: u32 = 22;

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
    install_from(RELEASES, asset, &target, progress)?;
    Ok(target)
}

/// `false` when `target` already is the published file.
fn install_from(
    releases: &str,
    asset: &str,
    target: &Path,
    progress: &Progress,
) -> Result<bool, String> {
    let agent = agent();
    // Expected hash, before downloading anything.
    let sums = text(&agent, &format!("{releases}/SHA2-256SUMS"))?;
    let expected = expected_hash(&sums, asset).ok_or("yt-dlp hash not found")?;
    if hash_of(target).is_some_and(|hash| hash == expected) {
        return Ok(false);
    }
    let partial = download(&agent, &format!("{releases}/{asset}"), target, &expected, progress)?;
    make_executable(&partial)?;
    std::fs::rename(&partial, target).map_err(|e| e.to_string())?;
    Ok(true)
}

fn hash_of(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).ok()?;
    Some(mixtape_core::signed::hex(&hasher.finalize()))
}

/// Whether it is time to look for a newer `yt-dlp`: `true` once in a while only, so that a
/// series of tracks that do not play does not download it each time.
pub(crate) fn may_renew() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    is_due(&mut LAST.lock().unwrap_or_else(PoisonError::into_inner), Instant::now())
}

fn is_due(
    last: &mut Option<Instant>,
    now: Instant,
) -> bool {
    let due = last.is_none_or(|at| now.duration_since(at) >= RENEW_EVERY);
    if due {
        *last = Some(now);
    }
    due
}

/// Brings the copy installed by the application up to date. Blocking.
pub(crate) fn renew() {
    if local_path().is_some_and(|p| p.is_file()) {
        // Without the network, or while another track uses it: the copy stays as it is.
        let _ = install(&Progress::default());
    }
}

/// Name of the Deno archive published for this machine, if there is one.
pub fn runtime_asset() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("deno-x86_64-pc-windows-msvc.zip"),
        ("windows", "aarch64") => Some("deno-aarch64-pc-windows-msvc.zip"),
        ("macos", "x86_64") => Some("deno-x86_64-apple-darwin.zip"),
        ("macos", "aarch64") => Some("deno-aarch64-apple-darwin.zip"),
        ("linux", "x86_64") => Some("deno-x86_64-unknown-linux-gnu.zip"),
        ("linux", "aarch64") => Some("deno-aarch64-unknown-linux-gnu.zip"),
        _ => None,
    }
}

/// Path of the local copy of Deno, whether or not it exists.
pub fn runtime_path() -> Option<PathBuf> {
    let name = if cfg!(windows) { "deno.exe" } else { "deno" };
    install_dir().map(|d| d.join(name))
}

/// The hash in a `.sha256sum` file of Deno: `hash  name`, or on Windows the table that
/// PowerShell prints, in capitals.
pub fn published_hash(sums: &str) -> Option<String> {
    sums.split_whitespace()
        .find(|word| word.len() == 64 && word.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
}

/// Downloads Deno, verifies it and keeps it next to `yt-dlp`. Blocking.
pub fn install_runtime(progress: &Progress) -> Result<PathBuf, String> {
    let asset = runtime_asset().ok_or("no Deno binary published for this machine")?;
    let target = runtime_path().ok_or("data folder not found")?;
    let agent = agent();
    let sums = text(&agent, &format!("{RUNTIME_RELEASES}/{asset}.sha256sum"))?;
    let expected = published_hash(&sums).ok_or("Deno hash not found")?;
    let url = format!("{RUNTIME_RELEASES}/{asset}");
    let archive = download(&agent, &url, &target.with_extension("zip"), &expected, progress)?;
    let unpacked = unpack(&archive, &target);
    // Only the program is kept.
    let _ = std::fs::remove_file(&archive);
    unpacked.map(|()| target)
}

/// Writes the file of `archive` that has the name of `target` at its place.
fn unpack(
    archive: &std::path::Path,
    target: &std::path::Path,
) -> Result<(), String> {
    let name = target.file_name().and_then(|n| n.to_str()).ok_or("data folder not found")?;
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut entry = zip.by_name(name).map_err(|e| e.to_string())?;
    let partial = target.with_extension("part");
    let mut out = std::fs::File::create(&partial).map_err(|e| e.to_string())?;
    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    drop(out);
    make_executable(&partial)?;
    std::fs::rename(&partial, target).map_err(|e| e.to_string())
}

/// What is there to play what the direct addresses do not give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    pub yt_dlp: Option<String>,
    /// Name and version, such as `deno 2.9.0`.
    pub runtime: Option<String>,
}

/// Runs the programs to ask them their version. Blocking.
pub fn tools() -> Tools {
    Tools {
        yt_dlp: crate::stream::version_of(crate::stream::command()),
        runtime: js_runtime(),
    }
}

pub fn has_js_runtime() -> bool {
    js_runtime().is_some()
}

fn js_runtime() -> Option<String> {
    let local = runtime_path().filter(|p| p.is_file());
    if let Some(found) = local.and_then(crate::stream::program_version) {
        return Some(found);
    }
    if let Some(found) = crate::stream::program_version("deno") {
        return Some(found);
    }
    crate::stream::program_version("node")
        .filter(|v| new_enough_node(v))
        .map(|v| format!("node {v}"))
}

/// `node --version` answers `v22.1.0`.
fn new_enough_node(version: &str) -> bool {
    let major = version.trim_start_matches('v').split('.').next();
    major.and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| m >= OLDEST_NODE)
}

fn text(
    agent: &ureq::Agent,
    url: &str,
) -> Result<String, String> {
    agent
        .get(url)
        .call()
        .map_err(|e| format!("download: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

/// Downloads `url` next to `target` and checks it against `expected`: returns the path of
/// the partial file, for the caller to put in place.
fn download(
    agent: &ureq::Agent,
    url: &str,
    target: &std::path::Path,
    expected: &str,
    progress: &Progress,
) -> Result<PathBuf, String> {
    let dir = target.parent().ok_or("data folder not found")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut response = agent.get(url).call().map_err(|e| format!("download: {e}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    progress.total.store(total, Ordering::SeqCst);

    let mut name = target.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let partial = target.with_file_name(name);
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
    if mixtape_core::signed::hex(&hasher.finalize()) != expected {
        let _ = std::fs::remove_file(&partial);
        return Err("SHA-256 hash mismatch: file refused".into());
    }
    Ok(partial)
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
    fn the_copy_is_only_replaced_by_the_published_file() {
        let published = b"new yt-dlp";
        let sums = |hash: &str| format!("{hash}  yt-dlp.exe\n").into_bytes();
        let hash = mixtape_core::signed::hex(&Sha256::digest(published));
        let server = crate::scripts::tests::serve(vec![
            ("/good/SHA2-256SUMS".into(), sums(&hash)),
            ("/good/yt-dlp.exe".into(), published.to_vec()),
            ("/bad/SHA2-256SUMS".into(), sums(&"0".repeat(64))),
            ("/bad/yt-dlp.exe".into(), published.to_vec()),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("yt-dlp.exe");
        std::fs::write(&target, "old yt-dlp").unwrap();
        let install = |from: &str| {
            let releases = format!("{}/{from}", server.address);
            install_from(&releases, "yt-dlp.exe", &target, &Progress::default())
        };
        assert!(install("bad").is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old yt-dlp");
        assert_eq!(install("good"), Ok(true));
        assert_eq!(std::fs::read(&target).unwrap(), published);
        let asked = server.asked.load(Ordering::SeqCst);
        assert_eq!(install("good"), Ok(false), "already up to date");
        assert_eq!(server.asked.load(Ordering::SeqCst), asked + 1, "only the hashes");
    }

    #[test]
    fn a_newer_version_is_looked_for_once_in_a_while() {
        let (mut last, start) = (None, Instant::now());
        assert!(is_due(&mut last, start));
        assert!(!is_due(&mut last, start + RENEW_EVERY / 2));
        assert!(is_due(&mut last, start + RENEW_EVERY));
    }

    #[test]
    fn reads_both_forms_of_deno_hashes() {
        let hash = "a1".repeat(32);
        let unix = format!("{hash}  deno-x86_64-unknown-linux-gnu.zip\n");
        let windows = format!(
            "\r\nAlgorithm : SHA256\r\nHash      : {}\r\nPath      : C:\\a\\deno.zip\r\n",
            hash.to_uppercase()
        );
        assert_eq!(published_hash(&unix), Some(hash.clone()));
        assert_eq!(published_hash(&windows), Some(hash));
        assert_eq!(published_hash("not found"), None);
    }

    #[test]
    fn old_node_is_not_a_runtime() {
        assert!(new_enough_node("v22.0.0"));
        assert!(new_enough_node("v26.1.3"));
        assert!(!new_enough_node("v20.11.1"));
        assert!(!new_enough_node("command not found"));
    }

    #[test]
    fn local_copy_lives_in_the_app_data_dir() {
        let path = local_path().expect("data folder");
        assert!(path.ends_with(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }));
        assert!(path.parent().is_some_and(|p| p.ends_with("bin")));
    }
}
