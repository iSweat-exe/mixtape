//! Addresses that only YouTube's own player can read.
//!
//! The television client serves tracks the others refuse, but hides each address behind two
//! puzzles (`signature` and `n`) whose answers are computed by the player of the website.
//! That player is downloaded, and the scripts of yt-dlp (`js/`, or a newer release of them:
//! see `scripts`) take the two computations out of it. They need a
//! JavaScript engine, which the application lends through [`ScriptRunner`]: phones run them
//! in a web view of their own, cut off from the network. Without one, this does nothing.

use std::fmt::Debug;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mixtape_provider::{Error, Result};
use serde_json::{Value, json};
use url::Url;

use crate::api::Endpoints;
use crate::scripts::{RETRY, ScriptSource, Scripts};

const PLAYER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// YouTube changes its player about every day; the previous ones go on working for a while.
const PLAYER_AGE: Duration = Duration::from_secs(6 * 3600);
/// A player weighs 3.5 MB.
const PLAYER_MAX: u64 = 16 * 1024 * 1024;

/// A JavaScript engine lent by the application.
pub trait ScriptRunner: Debug + Send + Sync {
    /// Runs `script`, the body of a function of one argument `input`, and returns the text
    /// it returns. The script is foreign code: it must reach neither the network nor the
    /// application. Blocking; it must end by itself, with an error when it takes too long.
    fn run(
        &self,
        script: &str,
        input: &str,
    ) -> std::result::Result<String, String>;
}

static RUNNER: OnceLock<Arc<dyn ScriptRunner>> = OnceLock::new();

/// Lends a JavaScript engine to every [`crate::YtMusic`]. Only the first one is kept.
pub fn set_script_runner(runner: Arc<dyn ScriptRunner>) {
    let _ = RUNNER.set(runner);
}

pub(crate) fn runner() -> Option<Arc<dyn ScriptRunner>> {
    RUNNER.get().cloned()
}

#[derive(Debug)]
enum Code {
    /// As downloaded: the first question takes a second or more.
    Whole(String),
    /// Cut down by the solver to what it needs: a few hundredths. Only the scripts of the
    /// same release (`by`) can read it.
    Prepared { code: String, by: String },
}

/// The player of the website, and the date YouTube knows it by.
#[derive(Debug)]
struct Player {
    path: String,
    timestamp: u64,
    code: Code,
    fetched: Instant,
}

/// Solves the puzzles, and keeps the player from one track to the next.
#[derive(Debug)]
pub(crate) struct Solver {
    player: Mutex<Option<Player>>,
    scripts: Arc<ScriptSource>,
}

/// An address and its two puzzles, as found in `signatureCipher`.
#[derive(Debug, PartialEq, Eq)]
struct Puzzle {
    url: Url,
    signature: String,
    /// The parameter that carries the solved signature.
    parameter: String,
    n: Option<String>,
}

impl Solver {
    pub fn new(scripts: Arc<ScriptSource>) -> Self {
        Self { player: Mutex::default(), scripts }
    }

    pub fn scripts(&self) -> &Arc<ScriptSource> {
        &self.scripts
    }

    /// `tag`: the release of the scripts that will read the player.
    fn with_player<T>(
        &self,
        endpoints: &Endpoints,
        path: &str,
        tag: &str,
        use_it: impl FnOnce(&mut Player) -> Result<T>,
    ) -> Result<T> {
        // Held while the solver works: two tracks asked for at once prepare one player.
        let mut slot = self.player.lock().unwrap_or_else(PoisonError::into_inner);
        let mut player = match slot.take() {
            Some(p) if p.path == path && p.fetched.elapsed() < PLAYER_AGE && p.code.is_for(tag) => {
                p
            }
            _ => Player::fetch(endpoints, path)?,
        };
        let result = use_it(&mut player);
        *slot = Some(player);
        result
    }

    /// The date of the player, to be told to YouTube: the puzzles are made for it.
    pub fn timestamp(
        &self,
        endpoints: &Endpoints,
        path: &str,
    ) -> Result<u64> {
        let tag = &self.scripts.current().tag;
        self.with_player(endpoints, path, tag, |player| Ok(player.timestamp))
    }

    /// The readable address of a `signatureCipher`. When the scripts cannot read it, a newer
    /// release of them is looked for, then the built-in ones are tried.
    pub fn address(
        &self,
        endpoints: &Endpoints,
        path: &str,
        cipher: &str,
        runner: &dyn ScriptRunner,
    ) -> Result<String> {
        let puzzle = Puzzle::parse(cipher).ok_or_else(|| failed("unreadable address"))?;
        let read = |scripts: &Scripts| {
            self.with_player(endpoints, path, &scripts.tag, |player| {
                player.solve(&puzzle, scripts, runner)
            })
            .map(|(signature, n)| puzzle.solved(&signature, n.as_deref()))
        };
        let first = match read(&self.scripts.current()) {
            // Without the network, other scripts would do no better.
            Err(e) if !matches!(e, Error::Network(_)) => e,
            done => return done,
        };
        if self.scripts.refresh(RETRY)
            && let Ok(address) = read(&self.scripts.current())
        {
            return Ok(address);
        }
        if let Some(built_in) = self.scripts.fallback()
            && let Ok(address) = read(&built_in)
        {
            self.scripts.go_back(built_in);
            return Ok(address);
        }
        Err(first)
    }

    /// The answers were not accepted: the next track starts from a new player, and from newer
    /// scripts if there are any. Blocking.
    pub fn distrust(&self) {
        *self.player.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.scripts.refresh(RETRY);
    }
}

impl Code {
    fn is_for(
        &self,
        tag: &str,
    ) -> bool {
        match self {
            Self::Whole(_) => true,
            Self::Prepared { by, .. } => by == tag,
        }
    }
}

fn failed(why: &str) -> Error {
    Error::Other(format!("YouTube's player could not be read: {why}"))
}

fn download(url: &str) -> Result<String> {
    crate::api::agent()
        .get(url)
        .header("User-Agent", PLAYER_UA)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(PLAYER_MAX).read_to_string())
        .map_err(|e| Error::Network(e.to_string()))
}

impl Player {
    fn fetch(
        endpoints: &Endpoints,
        path: &str,
    ) -> Result<Self> {
        let page = download(&format!("{}/iframe_api", endpoints.player))?;
        let id = player_id(&page).ok_or_else(|| failed("no version found"))?;
        let code = download(&format!("{}/s/player/{id}/{path}", endpoints.player))?;
        let timestamp = timestamp(&code).ok_or_else(|| failed("no date found"))?;
        Ok(Self {
            path: path.to_owned(),
            timestamp,
            code: Code::Whole(code),
            fetched: Instant::now(),
        })
    }

    fn solve(
        &mut self,
        puzzle: &Puzzle,
        scripts: &Scripts,
        runner: &dyn ScriptRunner,
    ) -> Result<(String, Option<String>)> {
        let mut requests = vec![json!({ "type": "sig", "challenges": [puzzle.signature] })];
        if let Some(n) = &puzzle.n {
            requests.push(json!({ "type": "n", "challenges": [n] }));
        }
        let input = match &self.code {
            Code::Whole(code) => json!({
                "type": "player", "player": code, "requests": requests, "output_preprocessed": true,
            }),
            Code::Prepared { code, .. } => json!({
                "type": "preprocessed", "preprocessed_player": code, "requests": requests,
            }),
        };
        let output = runner
            .run(&scripts.body, &input.to_string())
            .map_err(|e| failed(first_line(&e)))?;
        let mut output: Value =
            serde_json::from_str(&output).map_err(|_| failed("the answer is not one"))?;
        let prepared = output.get_mut("preprocessed_player").map(Value::take);
        let signature = answer(&output, 0, &puzzle.signature)?;
        let n = puzzle.n.as_ref().map(|n| answer(&output, 1, n)).transpose()?;
        // Only once it gave answers: otherwise other scripts need the whole player.
        if let Some(Value::String(code)) = prepared {
            self.code = Code::Prepared { code, by: scripts.tag.clone() };
        }
        Ok((signature, n))
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// The answer to `question` in the response number `index`.
fn answer(
    output: &Value,
    index: usize,
    question: &str,
) -> Result<String> {
    let response = output.get("responses").and_then(|r| r.get(index)).unwrap_or(output);
    if let Some(error) = response.get("error").and_then(Value::as_str) {
        return Err(failed(first_line(error)));
    }
    response
        .get("data")
        .and_then(|data| data.get(question)?.as_str())
        .filter(|found| !found.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| failed("no answer"))
}

/// The version in `…/player/<8 hexadecimal digits>/…` (the slashes may be escaped).
fn player_id(page: &str) -> Option<&str> {
    page.split("player").find_map(|rest| {
        let rest = rest.trim_start_matches('\\').strip_prefix('/')?;
        let id = rest.get(..8)?;
        let closed = rest[8..].trim_start_matches('\\').starts_with('/');
        (closed && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
    })
}

/// The number after `signatureTimestamp:` or `sts:`, of 5 to 8 digits.
fn timestamp(code: &str) -> Option<u64> {
    ["signatureTimestamp", "sts"].iter().find_map(|name| {
        code.split(name).skip(1).find_map(|rest| {
            let rest = rest.trim_start().strip_prefix(':')?.trim_start();
            let end = rest.bytes().take_while(u8::is_ascii_digit).count();
            (5..=8).contains(&end).then(|| rest[..end].parse().ok())?
        })
    })
}

impl Puzzle {
    fn parse(cipher: &str) -> Option<Self> {
        let field = |name: &str| {
            url::form_urlencoded::parse(cipher.as_bytes())
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        let url = Url::parse(&field("url")?).ok()?;
        let n = url.query_pairs().find(|(key, _)| key == "n").map(|(_, n)| n.into_owned());
        Some(Self {
            signature: field("s")?,
            parameter: field("sp").unwrap_or_else(|| "signature".into()),
            n,
            url,
        })
    }

    fn solved(
        &self,
        signature: &str,
        n: Option<&str>,
    ) -> String {
        let mut url = self.url.clone();
        url.query_pairs_mut()
            .clear()
            .extend_pairs(self.url.query_pairs().map(|(key, value)| match n {
                Some(n) if key == "n" => (key, n.to_owned().into()),
                _ => (key, value),
            }))
            .append_pair(&self.parameter, signature);
        url.into()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::scripts::SolverReleases;
    use crate::scripts::tests::serve;

    fn built_in() -> Arc<Scripts> {
        ScriptSource::built_in_only().current()
    }

    /// Fails with every release but one.
    #[derive(Debug)]
    struct OnlyWith(&'static str);

    impl ScriptRunner for OnlyWith {
        fn run(
            &self,
            script: &str,
            input: &str,
        ) -> std::result::Result<String, String> {
            let input: Value = serde_json::from_str(input).unwrap();
            // Only the new scripts have prepared a player when the built-in ones are asked.
            assert!(input["type"] == "player" || script.contains(NEW), "prepared by others");
            if !script.contains(self.0) {
                return Err("cannot read this player".into());
            }
            Pretend::default().run("jsc return JSON.stringify", &input.to_string())
        }
    }

    const NEW: &str = "var jsc = 'new';";
    /// Found in the built-in scripts, not in the new ones.
    const OLD: &str = "SPDX-License-Identifier";

    #[test]
    fn a_player_the_scripts_cannot_read_calls_for_newer_ones() {
        let sha256 = |text: &str| {
            use sha2::Digest;
            format!("sha256:{}", mixtape_core::signed::hex(&sha2::Sha256::digest(text)))
        };
        let latest = json!({ "tag_name": "99.0.0", "assets": [
            { "name": "yt.solver.lib.min.js", "digest": sha256("var lib;") },
            { "name": "yt.solver.core.min.js", "digest": sha256(NEW) },
        ]});
        let server = serve(vec![
            ("/iframe_api".into(), b"/s/player/0123abcd/".to_vec()),
            ("/s/player/0123abcd/base.js".into(), b"{sts:20802}".to_vec()),
            ("/latest".into(), latest.to_string().into_bytes()),
            ("/99.0.0/yt.solver.lib.min.js".into(), b"var lib;".to_vec()),
            ("/99.0.0/yt.solver.core.min.js".into(), NEW.into()),
        ]);
        let endpoints = Endpoints { player: server.address.clone(), ..Endpoints::default() };
        let releases = SolverReleases {
            latest: format!("{}/latest", server.address),
            downloads: server.address.clone(),
        };
        let solver = Solver::new(Arc::new(ScriptSource::with(Some(releases), None)));
        let ask = |runner| solver.address(&endpoints, "base.js", CIPHER, &runner);
        assert!(ask(OnlyWith(NEW)).unwrap().contains("sig=DC%3DBA"));
        assert_eq!(solver.scripts().current().tag, "99.0.0");
        // The player is downloaded once: the first scripts left it whole.
        assert_eq!(server.asked.load(Ordering::SeqCst), 5);

        // What one release prepared is not given to another.
        assert!(ask(OnlyWith(OLD)).unwrap().contains("sig=DC%3DBA"));
        assert_eq!(solver.scripts().current().tag, built_in().tag, "back to the built-in ones");

        // Nothing works: the first failure is told, and GitHub is not asked each time.
        solver.distrust();
        let before = server.asked.load(Ordering::SeqCst);
        for _ in 0..3 {
            let error = ask(OnlyWith("nothing has this")).unwrap_err().to_string();
            assert!(error.ends_with("cannot read this player"), "{error}");
        }
        assert_eq!(server.asked.load(Ordering::SeqCst), before + 2, "only the player");
    }

    const CIPHER: &str =
        "s=AB%3D%3DCD&sp=sig&url=https%3A%2F%2Fx.test%2Fv%3Fa%3D1%252C2%26n%3Dqwerty%26clen%3D9";

    /// Answers like the solver, without its work.
    #[derive(Debug, Default)]
    struct Pretend {
        asked: Mutex<Vec<String>>,
        output: Option<&'static str>,
    }

    impl ScriptRunner for Pretend {
        fn run(
            &self,
            script: &str,
            input: &str,
        ) -> std::result::Result<String, String> {
            assert!(script.contains("jsc") && script.contains("return JSON.stringify"));
            let input: Value = serde_json::from_str(input).unwrap();
            self.asked.lock().unwrap().push(input["type"].as_str().unwrap().to_owned());
            Ok(self.output.map_or_else(
                || {
                    json!({"type": "result", "preprocessed_player": "short", "responses": [
                        {"type": "result", "data": {"AB==CD": "DC=BA"}},
                        {"type": "result", "data": {"qwerty": "solved"}}]})
                    .to_string()
                },
                str::to_owned,
            ))
        }
    }

    fn player() -> Player {
        Player {
            path: "base.js".into(),
            timestamp: 20_802_001,
            code: Code::Whole("long".into()),
            fetched: Instant::now(),
        }
    }

    #[test]
    fn the_address_is_put_back_together() {
        let puzzle = Puzzle::parse(CIPHER).unwrap();
        assert_eq!(puzzle.signature, "AB==CD");
        assert_eq!(puzzle.n.as_deref(), Some("qwerty"));
        assert_eq!(
            puzzle.solved("DC=BA", Some("solved")),
            "https://x.test/v?a=1%2C2&n=solved&clen=9&sig=DC%3DBA"
        );
        assert_eq!(Puzzle::parse("s=1&sp=sig"), None);
    }

    #[test]
    fn the_player_is_only_prepared_once() {
        let runner = Pretend::default();
        let mut player = player();
        let puzzle = Puzzle::parse(CIPHER).unwrap();
        for _ in 0..2 {
            let (signature, n) = player.solve(&puzzle, &built_in(), &runner).unwrap();
            assert_eq!((signature.as_str(), n.as_deref()), ("DC=BA", Some("solved")));
        }
        assert_eq!(*runner.asked.lock().unwrap(), ["player", "preprocessed"]);
    }

    #[test]
    fn a_failure_is_told_in_one_line() {
        let puzzle = Puzzle::parse(CIPHER).unwrap();
        for (output, expected) in [
            (r#"{"type":"error","error":"broken\nat line 1"}"#, "broken"),
            (r#"{"responses":[{"type":"error","error":"no sig\nstack"}]}"#, "no sig"),
            (r#"{"responses":[{"type":"result","data":{}}]}"#, "no answer"),
            ("oops", "the answer is not one"),
        ] {
            let runner = Pretend { output: Some(output), ..Pretend::default() };
            let error = player().solve(&puzzle, &built_in(), &runner).unwrap_err().to_string();
            assert!(error.ends_with(&format!(": {expected}")), "{error}");
        }
    }

    #[test]
    fn the_version_and_date_of_the_player() {
        let page =
            r"var player = 1; u='https:\/\/www.youtube.com\/s\/player\/e03ac44d\/www-widgetapi';";
        assert_eq!(player_id(page), Some("e03ac44d"));
        assert_eq!(player_id("/s/player/0123abcd/x"), Some("0123abcd"));
        assert_eq!(player_id("/player/0123\u{e9}bcd/x player/"), None);
        assert_eq!(timestamp("a.sts;x={sts:1};y={signatureTimestamp: 20802001}"), Some(20_802_001));
        assert_eq!(timestamp("{sts:\"a\",b:{sts:20802}}"), Some(20_802));
        assert_eq!(timestamp("sts:123456789"), None);
    }
}
