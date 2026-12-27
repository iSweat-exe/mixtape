//! `update-key` and `sign-feed`: the signature of the update feed.
//!
//! The secret key stays on the computer of whoever publishes, never on GitHub: that is what
//! makes a stolen account or token useless against installed applications. Signing is
//! therefore a step done by hand, after the release (see `crates/app-tauri/README.md`).

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use mixtape_core::feed::{Feed, PURPOSE};
use mixtape_core::signed::{PublicKey, SecretKey, hex};

use crate::feed::option;

/// Relative to the workspace root.
const PUBLIC_KEY: &str = "crates/desktop/update.pub";

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes the public key of the secret key in `args[0]`, which is made if there is none.
pub fn key_cmd(args: &[String]) -> Result<ExitCode, String> {
    let [secret] = args else {
        return Err("usage: update-key <secret key file, outside of the repository>".into());
    };
    let root = crate::root();
    let public = make_key(Path::new(secret), &root, &root.join(PUBLIC_KEY))?;
    println!(
        "{PUBLIC_KEY}: {public}\nKeep a copy of {secret}: without it, no update can be signed."
    );
    Ok(ExitCode::SUCCESS)
}

fn make_key(
    secret: &Path,
    repository: &Path,
    public: &Path,
) -> Result<PublicKey, String> {
    let absolute = std::path::absolute(secret).map_err(|e| e.to_string())?;
    let folder = absolute.parent().ok_or("not a file")?;
    let folder = folder.canonicalize().map_err(|e| format!("{}: {e}", folder.display()))?;
    if folder.starts_with(repository.canonicalize().map_err(|e| e.to_string())?) {
        return Err("the secret key must be kept outside of the repository".into());
    }
    if !secret.exists() {
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options
            .open(secret)
            .and_then(|mut file| writeln!(file, "{}", hex(&seed)))
            .map_err(|e| format!("{}: {e}", secret.display()))?;
    }
    let key = SecretKey::parse(&read(secret)?)?.public();
    std::fs::write(public, format!("{key}\n")).map_err(|e| format!("{}: {e}", public.display()))?;
    Ok(key)
}

pub fn feed_cmd(args: &[String]) -> Result<ExitCode, String> {
    let required = |name: &str| option(args, name).ok_or(format!("option {name} missing"));
    let (secret, feed, out) = (required("--key")?, required("--feed")?, required("--out")?);
    let public = PublicKey::parse(&read(&crate::root().join(PUBLIC_KEY))?);
    let (signed, summary) = sign(&read(Path::new(secret))?, public, &read(Path::new(feed))?)?;
    std::fs::write(out, signed).map_err(|e| format!("{out}: {e}"))?;
    println!("{summary}\nsigned: {out}\nPublish it only if these are the files you released.");
    Ok(ExitCode::SUCCESS)
}

/// The signed feed, and what it makes applications install.
fn sign(
    secret: &str,
    public: Option<PublicKey>,
    feed: &str,
) -> Result<(String, String), String> {
    let key = SecretKey::parse(secret)?;
    if public != Some(key.public()) {
        return Err(format!("{PUBLIC_KEY} does not hold the public key of this secret key"));
    }
    let read: Feed = serde_json::from_str(feed).map_err(|e| format!("not a feed: {e}"))?;
    let files = read.channels.iter().flat_map(|(channel, entry)| {
        entry.platforms.iter().map(move |(platform, asset)| {
            format!("{channel} {} {platform}\n  {}\n  {}", entry.version, asset.url, asset.sha256)
        })
    });
    let summary = files.collect::<Vec<_>>().join("\n");
    Ok((key.sign(PURPOSE, feed)?, summary))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_signs_the_feed() {
        let dir = tempfile::tempdir().unwrap();
        let repository = dir.path().join("repository");
        std::fs::create_dir(&repository).unwrap();
        let (secret, public) = (dir.path().join("update.key"), repository.join("update.pub"));

        let key = make_key(&secret, &repository, &public).unwrap();
        assert_eq!(make_key(&secret, &repository, &public).unwrap(), key, "the same key again");
        assert_eq!(PublicKey::parse(&read(&public).unwrap()), Some(key));
        assert!(make_key(&repository.join("key"), &repository, &public).is_err());

        let feed = r#"{"version":"1.0.0","channels":{"stable":{"version":"1.0.0","platforms":{
            "linux-x86_64":{"url":"https://x/a","sha256":"ab"}}}}}"#;
        let seed = read(&secret).unwrap();
        let (signed, summary) = sign(&seed, Some(key), feed).unwrap();
        assert_eq!(key.open(PURPOSE, &signed).unwrap(), feed);
        assert_eq!(summary, "stable 1.0.0 linux-x86_64\n  https://x/a\n  ab");
        assert!(sign(&seed, None, feed).is_err(), "the application has no key");
        assert!(sign(&"07".repeat(32), Some(key), feed).is_err(), "another key");
        assert!(sign(&seed, Some(key), "{}").is_err(), "not a feed");
    }
}
