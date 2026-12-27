//! The scripts that read YouTube's player (see `solver`), from the releases of
//! <https://github.com/yt-dlp/ejs>. Those built into the application stop working when
//! YouTube changes its player enough: a newer release then takes their place, without
//! publishing the application again.
//!
//! A release is only taken whole, from its tag, when each file has the SHA-256 GitHub
//! announces. It is foreign code, like the player itself: it only ever runs in the engine of
//! [`crate::ScriptRunner`], cut off from the network and from the application. When it does
//! not work, the built-in scripts are used again.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use mixtape_core::signed::hex;
use mixtape_core::{atomic_write, layout, now_ms};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The release of the files in `js/`.
const BUILT_IN: &str = "0.9.0";
const LIB: &str = "yt.solver.lib.min.js";
const CORE: &str = "yt.solver.core.min.js";
/// What is known of the kept files, next to them.
const STATE: &str = "release.json";
/// Both files weigh 150 kB today.
const MAX_SCRIPT: u64 = 2 * 1024 * 1024;
const MAX_ANSWER: u64 = 1024 * 1024;

/// How often a newer release is asked for while music plays.
pub(crate) const AGE: Duration = Duration::from_secs(24 * 3600);
/// The same, when the player could not be read.
pub(crate) const RETRY: Duration = Duration::from_secs(3600);

/// Where the releases are published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolverReleases {
    /// Describes the latest one, as the API of GitHub does.
    pub latest: String,
    /// The files are at `<downloads>/<tag>/<name>`.
    pub downloads: String,
}

impl Default for SolverReleases {
    fn default() -> Self {
        Self {
            latest: "https://api.github.com/repos/yt-dlp/ejs/releases/latest".into(),
            downloads: "https://github.com/yt-dlp/ejs/releases/download".into(),
        }
    }
}

/// One release, ready to run.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Scripts {
    pub tag: String,
    /// The body of a function whose argument `input` holds the question, and which returns
    /// the answer, both as JSON texts.
    pub body: String,
}

impl Scripts {
    fn new(
        tag: &str,
        lib: &str,
        core: &str,
    ) -> Self {
        let body = [
            // Missing from the web views of older phones.
            "if (typeof globalThis.structuredClone !== 'function') ",
            "globalThis.structuredClone = function (x) { return JSON.parse(JSON.stringify(x)); };\n",
            lib,
            "\nfunction require(name) { return (lib.lib || lib)[name]; }\n",
            core,
            "\nreturn JSON.stringify((jsc.default || jsc)(JSON.parse(input)));\n",
        ]
        .concat();
        Self { tag: tag.to_owned(), body }
    }

    fn built_in() -> Self {
        Self::new(
            BUILT_IN,
            include_str!("../js/yt.solver.lib.min.js"),
            include_str!("../js/yt.solver.core.min.js"),
        )
    }

    /// `None` when the files are not the ones of `release`.
    fn checked(
        release: &Release,
        lib: &[u8],
        core: &[u8],
    ) -> Option<Self> {
        let text = |bytes: &[u8], sha256: &str| {
            (hex(&Sha256::digest(bytes)) == sha256)
                .then(|| std::str::from_utf8(bytes).ok().map(str::to_owned))?
        };
        version(&release.tag)?;
        Some(Self::new(&release.tag, &text(lib, &release.lib)?, &text(core, &release.core)?))
    }
}

/// `1.2.3`, and nothing else: the tag ends up in an address.
fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag
        .split('.')
        .map(|part| part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse::<u32>().ok())?);
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

fn is_newer(
    tag: &str,
    than: &str,
) -> bool {
    version(tag).is_some_and(|new| version(than).is_none_or(|old| new > old))
}

/// A release, and the SHA-256 of its two files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Release {
    tag: String,
    lib: String,
    core: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    /// `sha256:<hexadecimal>`.
    digest: Option<String>,
}

impl Release {
    /// From the answer of GitHub. A file without a digest is refused.
    fn parse(answer: &str) -> Option<Self> {
        let release: GhRelease = serde_json::from_str(answer).ok()?;
        let sha256 = |name: &str| {
            let asset = release.assets.iter().find(|a| a.name == name)?;
            asset.digest.as_deref()?.strip_prefix("sha256:").map(str::to_ascii_lowercase)
        };
        let (lib, core) = (sha256(LIB)?, sha256(CORE)?);
        Some(Self { tag: release.tag_name, lib, core })
    }
}

/// What is remembered from one launch to the next.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// When a newer release was last asked for, whatever came of it.
    asked_ms: u64,
    release: Option<Release>,
    /// A release that did not work: not taken again.
    rejected: Option<String>,
}

#[derive(Debug)]
struct State {
    scripts: Arc<Scripts>,
    kept: Kept,
}

/// The scripts in use, and where newer ones come from.
#[derive(Debug)]
pub(crate) struct ScriptSource {
    /// `None`: only the built-in scripts are used.
    remote: Option<SolverReleases>,
    dir: Option<PathBuf>,
    state: Mutex<State>,
}

impl ScriptSource {
    pub fn new(remote: Option<SolverReleases>) -> Self {
        Self::with(remote, layout::youtube_solver_dir())
    }

    pub fn with(
        remote: Option<SolverReleases>,
        dir: Option<PathBuf>,
    ) -> Self {
        let kept: Kept = dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join(STATE)).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        // An application updated since then may have newer scripts of its own.
        let downloaded = kept
            .release
            .as_ref()
            .filter(|r| remote.is_some() && is_newer(&r.tag, BUILT_IN))
            .zip(dir.as_ref())
            .and_then(|(release, dir)| {
                let read = |name| std::fs::read(dir.join(name)).ok();
                Scripts::checked(release, &read(LIB)?, &read(CORE)?)
            });
        let scripts = Arc::new(downloaded.unwrap_or_else(Scripts::built_in));
        Self { remote, dir, state: Mutex::new(State { scripts, kept }) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn current(&self) -> Arc<Scripts> {
        self.state().scripts.clone()
    }

    /// Asks for a newer release, unless that was done less than `age` ago. `true` when the
    /// scripts changed. Blocking.
    pub fn refresh(
        &self,
        age: Duration,
    ) -> bool {
        let Some(remote) = &self.remote else {
            return false;
        };
        {
            let mut state = self.state();
            let now = now_ms();
            // A date in the future comes from a clock that was wrong.
            let recent = state.kept.asked_ms <= now
                && u128::from(now - state.kept.asked_ms) < age.as_millis();
            if recent {
                return false;
            }
            state.kept.asked_ms = now;
            self.save(&state.kept);
        }
        self.newer(remote)
            .is_some_and(|(release, lib, core)| self.accept(release, &lib, &core))
    }

    /// Downloads the latest release, when it is above the one in use.
    fn newer(
        &self,
        remote: &SolverReleases,
    ) -> Option<(Release, Vec<u8>, Vec<u8>)> {
        let answer = download(&remote.latest, MAX_ANSWER)?;
        let release = Release::parse(std::str::from_utf8(&answer).ok()?)?;
        {
            let state = self.state();
            if !is_newer(&release.tag, &state.scripts.tag)
                || state.kept.rejected.as_ref() == Some(&release.tag)
            {
                return None;
            }
        }
        let file = |name: &str| {
            download(&format!("{}/{}/{name}", remote.downloads, release.tag), MAX_SCRIPT)
        };
        let (lib, core) = (file(LIB)?, file(CORE)?);
        Some((release, lib, core))
    }

    fn accept(
        &self,
        release: Release,
        lib: &[u8],
        core: &[u8],
    ) -> bool {
        let Some(scripts) = Scripts::checked(&release, lib, core) else {
            return false;
        };
        let mut state = self.state();
        state.scripts = Arc::new(scripts);
        if let Some(dir) = &self.dir {
            // Not kept: it will be downloaded again. Cut short, the SHA-256 will tell.
            let _ = std::fs::create_dir_all(dir);
            let _ = atomic_write(&dir.join(LIB), lib);
            let _ = atomic_write(&dir.join(CORE), core);
        }
        state.kept.release = Some(release);
        self.save(&state.kept);
        true
    }

    /// The built-in scripts, to be tried when those in use are others and do not work.
    pub fn fallback(&self) -> Option<Arc<Scripts>> {
        (self.state().scripts.tag != BUILT_IN).then(|| Arc::new(Scripts::built_in()))
    }

    /// Goes back to `working`, which read what the scripts in use could not.
    pub fn go_back(
        &self,
        working: Arc<Scripts>,
    ) {
        let mut state = self.state();
        let failed = std::mem::replace(&mut state.scripts, working);
        state.kept.release = None;
        state.kept.rejected = Some(failed.tag.clone());
        self.save(&state.kept);
    }

    fn save(
        &self,
        kept: &Kept,
    ) {
        if let (Some(dir), Ok(bytes)) = (&self.dir, serde_json::to_vec(kept)) {
            // Lost, it only makes the next question come sooner.
            let _ = std::fs::create_dir_all(dir);
            let _ = atomic_write(&dir.join(STATE), &bytes);
        }
    }

    #[cfg(test)]
    pub fn built_in_only() -> Self {
        Self::with(None, None)
    }

    #[cfg(test)]
    pub fn keep(
        dir: &std::path::Path,
        tag: &str,
        lib: &str,
        core: &str,
    ) {
        let sha256 = |text: &str| hex(&Sha256::digest(text));
        let release = Release { tag: tag.into(), lib: sha256(lib), core: sha256(core) };
        let source = Self::with(Some(SolverReleases::default()), Some(dir.to_path_buf()));
        assert!(source.accept(release, lib.as_bytes(), core.as_bytes()));
    }
}

/// `None` for anything but a whole file.
fn download(
    url: &str,
    most: u64,
) -> Option<Vec<u8>> {
    // GitHub refuses a request that names no application.
    let mut response = crate::api::agent().get(url).header("User-Agent", "mixtape").call().ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    // Longer than the limit is an error, not a shorter file.
    response.body_mut().with_config().limit(most).read_to_vec().ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A web server that answers each path from a list, and counts the questions.
    pub struct Server {
        pub address: String,
        pub asked: Arc<AtomicUsize>,
    }

    pub fn serve(files: Vec<(String, Vec<u8>)>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                let mut request = [0; 4096];
                let read = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default();
                let found = files.iter().find(|(name, _)| name == path);
                let (status, body) =
                    found.map_or(("404 Not Found", &b"no"[..]), |(_, body)| ("200 OK", body));
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body));
            }
        });
        Server { address, asked }
    }

    const NEW_LIB: &str = "var lib = 'new';";
    const NEW_CORE: &str = "var jsc = 'new';";

    /// A server that publishes release `tag`. `core` is what it really sends.
    fn published(
        tag: &str,
        core: &str,
    ) -> (Server, SolverReleases) {
        let digest = |text: &str| format!("sha256:{}", hex(&Sha256::digest(text)));
        let answer = serde_json::json!({ "tag_name": tag, "assets": [
            { "name": LIB, "digest": digest(NEW_LIB) },
            { "name": CORE, "digest": digest(NEW_CORE) },
        ]});
        let server = serve(vec![
            ("/latest".into(), answer.to_string().into_bytes()),
            (format!("/files/{tag}/{LIB}"), NEW_LIB.into()),
            (format!("/files/{tag}/{CORE}"), core.into()),
        ]);
        let releases = SolverReleases {
            latest: format!("{}/latest", server.address),
            downloads: format!("{}/files", server.address),
        };
        (server, releases)
    }

    #[test]
    fn a_newer_release_is_used_at_once_and_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (server, releases) = published("99.0.0", NEW_CORE);
        let open = || ScriptSource::with(Some(releases.clone()), Some(dir.path().join("solver")));
        let source = open();
        assert_eq!(source.current().tag, BUILT_IN);
        assert!(source.refresh(AGE));
        assert_eq!(source.current().tag, "99.0.0");
        assert!(source.current().body.contains(NEW_CORE));

        let again = open();
        assert_eq!(again.current(), source.current());
        // Asked for a moment ago, even by the launch before.
        assert!(!again.refresh(RETRY));
        assert_eq!(server.asked.load(Ordering::SeqCst), 3);
        // The same release is not downloaded twice.
        assert!(!again.refresh(Duration::ZERO));
        assert_eq!(server.asked.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn damaged_or_missing_files_leave_the_built_in_scripts() {
        let dir = tempfile::tempdir().unwrap();
        let open =
            || ScriptSource::with(Some(SolverReleases::default()), Some(dir.path().to_path_buf()));
        ScriptSource::keep(dir.path(), "99.0.0", NEW_LIB, NEW_CORE);
        assert_eq!(open().current().tag, "99.0.0");
        std::fs::write(dir.path().join(CORE), "var jsc = 'other';").unwrap();
        assert_eq!(open().current().tag, BUILT_IN, "changed");
        std::fs::remove_file(dir.path().join(CORE)).unwrap();
        assert_eq!(open().current().tag, BUILT_IN, "missing");
        std::fs::write(dir.path().join(STATE), "{").unwrap();
        assert_eq!(open().current().tag, BUILT_IN, "unreadable");
        // Older than what the application brings.
        ScriptSource::keep(dir.path(), "0.0.1", NEW_LIB, NEW_CORE);
        assert_eq!(open().current().tag, BUILT_IN);
    }

    #[test]
    fn a_release_that_is_not_sound_is_refused() {
        for (tag, core) in
            [("99.0.0", "var jsc = 'evil';"), ("0.1.0", NEW_CORE), ("../x", NEW_CORE)]
        {
            let (_server, releases) = published(tag, core);
            let source = ScriptSource::with(Some(releases), None);
            assert!(!source.refresh(Duration::ZERO), "{tag}");
            assert_eq!(source.current().tag, BUILT_IN);
        }
        let without = r#"{"tag_name":"99.0.0","assets":[{"name":"yt.solver.lib.min.js"}]}"#;
        assert_eq!(Release::parse(without), None);
        // Nobody answers, or nobody is to be asked.
        let nowhere = SolverReleases {
            latest: "http://127.0.0.1:1/".into(),
            downloads: "http://127.0.0.1:1".into(),
        };
        let offline = ScriptSource::with(Some(nowhere), None);
        assert!(!offline.refresh(RETRY));
        assert!(offline.state().kept.asked_ms > 0, "not asked again for each track");
        assert!(!ScriptSource::built_in_only().refresh(Duration::ZERO));
    }

    #[test]
    fn a_release_that_does_not_work_is_not_taken_again() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, releases) = published("99.0.0", NEW_CORE);
        let open = || ScriptSource::with(Some(releases.clone()), Some(dir.path().to_path_buf()));
        let source = open();
        assert_eq!(source.fallback(), None, "already the built-in ones");
        assert!(source.refresh(Duration::ZERO));
        source.go_back(source.fallback().unwrap());
        assert_eq!(source.current().tag, BUILT_IN);
        assert!(!source.refresh(Duration::ZERO));
        assert!(!open().refresh(Duration::ZERO), "even after a restart");
    }

    #[test]
    fn a_wrong_clock_does_not_stop_the_updates() {
        let (_server, releases) = published("99.0.0", NEW_CORE);
        let source = ScriptSource::with(Some(releases), None);
        source.state().kept.asked_ms = u64::MAX;
        assert!(source.refresh(AGE));
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("0.9.0", "0.9.0"));
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "+1.2.3", "1.2.3/..", "v1.2.3"] {
            assert_eq!(version(bad), None, "{bad}");
        }
        assert!(version(BUILT_IN).is_some());
    }
}
