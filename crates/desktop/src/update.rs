//! Updates: check, background download, install.
//!
//! The feed is a JSON file that CI generates at each GitHub release (see
//! `.github/workflows/release.yml` and `cargo run -p xtask -- feed`). Its format, shared with the
//! generator, is described in [`mixtape_core::feed`]: one entry per
//! release channel (`stable`, `rc`, `beta`, `alpha`, `dev`).
//!
//! An installation follows the channel of its own version (`0.6.0-beta.2` follows `beta`,
//! so it also gets `rc` and stable releases; `0.5.0` only gets stable ones).
//! `MIXTAPE_UPDATE_CHANNEL` (at runtime) selects another channel.
//!
//! The feed address is fixed at compile time (`MIXTAPE_UPDATE_FEED`, set by the release CI):
//! a locally built version checks nothing. The feed is only believed when it is signed by the
//! key of `update.pub`, whose secret half is never on GitHub: taking over the repository is
//! not enough to publish an update. The feed holds the SHA-256 of each file, which the
//! downloaded one is checked against before being offered.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

pub use mixtape_core::feed::{Feed, Release};
use mixtape_core::layout;
use mixtape_core::signed::{PublicKey, hex};
use mixtape_core::version::{Channel, Version};

/// The public key, in hexadecimal. Empty: the feed is not signed. The release workflow
/// refuses to publish in that state.
const PUBLIC_KEY: &str = include_str!("../update.pub");
/// Largest file accepted when the feed does not say its size. Packages weigh about 100 MB.
const MAX_SIZE: u64 = 1024 * 1024 * 1024;

/// Feed address, if there is one for this version.
pub fn feed_url() -> Option<&'static str> {
    option_env!("MIXTAPE_UPDATE_FEED").filter(|u| !u.trim().is_empty())
}

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// This binary's platform, as the feed names it.
pub fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

/// Followed channel: that of the running version, unless `MIXTAPE_UPDATE_CHANNEL` overrides it.
pub fn channel() -> Channel {
    std::env::var("MIXTAPE_UPDATE_CHANNEL")
        .ok()
        .and_then(|name| Channel::parse(&name))
        .or_else(|| Version::parse(CURRENT).map(|v| v.channel()))
        .unwrap_or(Channel::Stable)
}

/// Reads the feed and returns the update for this platform, if any. Blocking.
pub fn check(url: &str) -> Result<Option<Release>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let text = agent
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let key = match PUBLIC_KEY.trim() {
        "" => None,
        // A damaged key must not pass for "not signed".
        text => Some(PublicKey::parse(text).ok_or("the key of the updates is unreadable")?),
    };
    Ok(release_for(&read_feed(&text, key)?, &platform(), channel()))
}

/// Reads the published feed. With a `key`, only if it carries its signature.
fn read_feed(
    text: &str,
    key: Option<PublicKey>,
) -> Result<Feed, String> {
    let feed = match key {
        Some(key) => &key.open(mixtape_core::feed::PURPOSE, text)?,
        None => text,
    };
    serde_json::from_str(feed).map_err(|e| e.to_string())
}

/// The feed's update for this installation: the newest update on the followed channel that
/// is above [`CURRENT`], with a file for `platform`.
pub fn release_for(
    feed: &Feed,
    platform: &str,
    channel: Channel,
) -> Option<Release> {
    feed.update_for(CURRENT, channel, platform)
}

/// Progress of a download, readable from the UI.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

/// Name of the downloaded file: the end of its address, when it is a plain name.
fn file_name(url: &str) -> &str {
    url.rsplit('/')
        .next()
        .filter(|name| {
            !name.starts_with('.')
                && name.bytes().any(|b| b.is_ascii_alphanumeric())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        .unwrap_or("mixtape-update")
}

/// Downloads and verifies the installer. Blocking; cancellable via `progress.cancel`.
pub fn download(
    release: &Release,
    progress: Arc<Progress>,
) -> Result<PathBuf, String> {
    let dir = layout::updates_dir().ok_or("cache folder not found")?;
    // Installers of the versions before. Best effort: Windows keeps the one that is running.
    let _ = std::fs::remove_dir_all(&dir);
    download_to(&dir, release, &progress)
}

fn download_to(
    dir: &Path,
    release: &Release,
    progress: &Progress,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(file_name(&release.asset.url));
    let partial = path.with_extension("part");
    let kept = fetch(release, &partial, progress).and_then(|digest| {
        if digest.eq_ignore_ascii_case(release.asset.sha256.trim()) {
            std::fs::rename(&partial, &path).map_err(|e| e.to_string())
        } else {
            Err("SHA-256 mismatch: file rejected".into())
        }
    });
    if kept.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    kept.map(|()| path)
}

/// Writes the file of `release` to `partial` and returns its SHA-256.
fn fetch(
    release: &Release,
    partial: &Path,
    progress: &Progress,
) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        // No global limit (large file), but a silent server ends in an error.
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut response = agent.get(&release.asset.url).call().map_err(|e| e.to_string())?;
    // The feed gives the exact size: a server that sends more is not sending this file.
    let most = Some(release.asset.size).filter(|s| *s > 0).unwrap_or(MAX_SIZE);
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(release.asset.size);
    if total > most {
        return Err(TOO_LARGE.into());
    }
    progress.total.store(total, Ordering::SeqCst);
    let mut reader = response.body_mut().as_reader();
    let mut file = std::fs::File::create(partial).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut written = 0;
    loop {
        if progress.cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        written += n as u64;
        if written > most {
            return Err(TOO_LARGE.into());
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        progress.done.fetch_add(n as u64, Ordering::SeqCst);
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(hex(&hasher.finalize()))
}

const TOO_LARGE: &str = "the file is larger than announced: rejected";

/// Launches the installation. On Windows the NSIS installer replaces the app; on Linux the
/// AppImage replaces the current file; on macOS the disk image opens. The caller then quits
/// the application.
pub fn install(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new(path)
            .arg("/P") // unattended install, with a progress bar
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let current = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .ok_or("not an AppImage install: update through your package manager")?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        std::fs::rename(path, &current)
            .or_else(|_| std::fs::copy(path, &current).map(|_| ()))
            .map_err(|e| e.to_string())?;
        std::process::Command::new(&current)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = path;
        Err("phones are updated by installing the new package".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::feed::{Asset, PURPOSE};
    use mixtape_core::signed::SecretKey;
    use mixtape_core::version::is_newer as newer;

    use super::*;

    const FEED: &str = r#"{"version":"99.0.0","platforms":{}}"#;

    #[test]
    fn a_feed_is_only_read_when_signed_by_the_key() {
        let ours = SecretKey::parse(&"07".repeat(32)).unwrap();
        let theirs = SecretKey::parse(&"08".repeat(32)).unwrap();
        let key = Some(ours.public());
        let signed = ours.sign(PURPOSE, FEED).unwrap();
        assert_eq!(read_feed(&signed, key).unwrap().version, "99.0.0");
        assert!(read_feed(FEED, key).is_err(), "without a signature");
        assert!(read_feed(&theirs.sign(PURPOSE, FEED).unwrap(), key).is_err());
        assert!(read_feed(&signed.replace("99.0.0", "99.0.1"), key).is_err());
        assert_eq!(read_feed(FEED, None).unwrap().version, "99.0.0");
    }

    #[test]
    fn the_key_in_the_repository_is_one_or_nothing() {
        assert!(PUBLIC_KEY.trim().is_empty() || PublicKey::parse(PUBLIC_KEY).is_some());
    }

    #[test]
    fn a_file_name_never_leaves_the_folder() {
        assert_eq!(
            file_name("https://x/v1/Mixtape_1.0.0_x64-setup.exe"),
            "Mixtape_1.0.0_x64-setup.exe"
        );
        for bad in [
            "https://x/",
            "https://x/..",
            "https://x/..\\..\\a.exe",
            "https://x/a?b",
            "https://x/-",
        ] {
            assert_eq!(file_name(bad), "mixtape-update", "{bad}");
        }
    }

    /// Downloads `body` from a local server, announced with this size and SHA-256.
    /// `length`: whether the server says how much it sends.
    fn downloaded(
        dir: &Path,
        body: &'static [u8],
        size: u64,
        sha256: &str,
        length: bool,
    ) -> Result<PathBuf, String> {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            let length =
                if length { format!("Content-Length: {}\r\n", body.len()) } else { String::new() };
            let head = format!("HTTP/1.1 200 OK\r\n{length}Connection: close\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
        });
        let release = Release {
            version: "99.0.0".into(),
            notes: String::new(),
            asset: Asset {
                url: format!("http://127.0.0.1:{port}/setup.exe"),
                sha256: sha256.into(),
                size,
            },
        };
        download_to(dir, &release, &Progress::default())
    }

    #[test]
    fn a_download_must_be_the_announced_file() {
        let dir = tempfile::tempdir().unwrap();
        let body = b"an installer";
        let sha256 = hex(&Sha256::digest(body));
        for length in [true, false] {
            let path = downloaded(dir.path(), body, body.len() as u64, &sha256, length).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), body);
            std::fs::remove_file(path).unwrap();

            let error = downloaded(dir.path(), body, 5, &sha256, length).unwrap_err();
            assert_eq!(error, TOO_LARGE);
            let error = downloaded(dir.path(), body, 0, &"0".repeat(64), length).unwrap_err();
            assert!(error.contains("SHA-256"), "{error}");
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "nothing is left behind");
    }

    #[test]
    fn compares_versions() {
        assert!(newer("0.4.0", "0.3.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(!newer("0.4.0", "0.4.0"));
        assert!(!newer("0.4.0-beta", "0.4.0"));
        // On a pre-release, the final version of the same number is an update.
        assert!(newer("0.4.0", "0.4.0-beta"));
        assert!(newer("0.4.0-beta.2", "0.4.0-beta.1"));
        // Incomplete numbers and metadata.
        assert!(!newer("1.2.0", "1.2"));
        assert!(!newer("1.2.0+build7", "1.2.0"));
        assert!(newer("0.10.0", "0.9.0"));
    }

    #[test]
    fn picks_the_platform_asset() {
        let feed: Feed = serde_json::from_str(
            r#"{"version":"99.0.0","notes":"Listen together","platforms":{
                "windows-x86_64":{"url":"https://x/a.exe","sha256":"ab","size":10}}}"#,
        )
        .unwrap();
        assert_eq!(
            release_for(&feed, "windows-x86_64", Channel::Stable).unwrap().asset.url,
            "https://x/a.exe"
        );
        assert!(release_for(&feed, "linux-x86_64", Channel::Stable).is_none());
        let old = Feed { version: "0.0.1".into(), ..feed };
        assert!(release_for(&old, "windows-x86_64", Channel::Stable).is_none());
    }
}
