//! Audio stream of a video.
//!
//! We ask for the stream description (`player`) with application clients that return
//! direct addresses: which ones is data, kept in `clients`, because YouTube stops serving
//! them one after the other. When none gives an address that works, the television client is
//! asked, whose addresses are read by `solver` where a JavaScript engine is available; then
//! `yt-dlp`, if it is installed (optional external fallback, never bundled, and impossible
//! on phones).

use std::process::Command;
use std::time::{Duration, Instant};

use mixtape_provider::{AudioSource, Error, Result};
use serde_json::{Value, json};

use crate::api::{Cookies, Endpoints, post_json, session_headers};
use crate::clients::{Ciphered, ClientSource, PlayerClient};
use crate::solver::{ScriptRunner, Solver};

/// Audio format kept from a `player` response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    pub itag: u64,
    pub url: String,
    pub mime: String,
    pub bitrate: u64,
    /// Size of the file, when the service tells it.
    pub length: Option<u64>,
}

/// Why a `player` response is not playable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unplayable {
    /// The service refuses (private video, age-restricted, region...).
    Refused { status: String, reason: String },
    /// Playable, but without a direct address (signature to decrypt).
    NoDirectUrl,
}

/// Best audio stream with a direct address. We prefer AAC (`audio/mp4`), which the
/// engine decodes everywhere, over Opus in WebM.
pub fn pick_format(response: &Value) -> std::result::Result<Format, Unplayable> {
    pick(response, "url")
}

/// Best audio stream whose address is in `field`: `url`, or `signatureCipher` when it has
/// to be solved. Without one, a picture with its sound, of which only the sound is read.
fn pick(
    response: &Value,
    field: &str,
) -> std::result::Result<Format, Unplayable> {
    let status = response
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .unwrap_or("OK");
    if status != "OK" {
        let reason = response
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        return Err(Unplayable::Refused { status: status.to_owned(), reason });
    }
    let list = |name: &str| {
        response
            .pointer(&format!("/streamingData/{name}"))
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
    };
    let read = |f: &Value| {
        Some(Format {
            itag: f.get("itag").and_then(Value::as_u64).unwrap_or(0),
            url: f.get(field)?.as_str()?.to_owned(),
            mime: f.get("mimeType")?.as_str()?.to_owned(),
            bitrate: f.get("bitrate").and_then(Value::as_u64).unwrap_or(0),
            length: f.get("contentLength").and_then(|n| n.as_str()?.parse().ok()),
        })
    };
    // A dubbed video comes with a track for each language, and quiet tracks may come with a
    // levelled copy: the original goes first.
    let original = |f: &Value| {
        let is = |path| f.pointer(path).and_then(Value::as_bool);
        (is("/audioTrack/audioIsDefault") != Some(false), is("/isDrc") != Some(true))
    };
    let sound = list("adaptiveFormats")
        .iter()
        .filter_map(|f| Some((original(f), read(f)?)))
        .filter(|(_, f)| f.mime.starts_with("audio/mp4"))
        .max_by_key(|(original, f)| (*original, f.bitrate))
        .map(|(_, f)| f);
    let picture = || {
        list("formats")
            .iter()
            .filter_map(read)
            .filter(|f| f.mime.starts_with("video/mp4") && f.mime.contains("mp4a"))
            // Only the sound is wanted: the lightest picture.
            .min_by_key(|f| f.bitrate)
    };
    sound.or_else(picture).ok_or(Unplayable::NoDirectUrl)
}

/// Time during which a client whose address was refused goes after the others.
const CLIENT_COOLDOWN: Duration = Duration::from_secs(180);
/// When nothing plays, the published list of clients is asked for again after this time.
const RETRY_LIST: Duration = Duration::from_secs(10 * 60);

/// Memory of application clients: the one that succeeded last is tried first, those
/// whose address was just refused (anti-bot token) go after. Avoids repeating, track
/// after track, the same doomed attempts.
#[derive(Debug, Default)]
pub struct ClientHealth {
    inner: std::sync::Mutex<Health>,
}

#[derive(Debug, Default)]
struct Health {
    last_ok: Option<String>,
    failed: std::collections::HashMap<String, Instant>,
}

impl ClientHealth {
    /// Clients in trial order. None is ever excluded: while cooling down, a client only
    /// goes last.
    fn order<'a>(
        &self,
        clients: &'a [PlayerClient],
    ) -> Vec<&'a PlayerClient> {
        let health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let cooling = |c: &PlayerClient| {
            health.failed.get(&c.key).is_some_and(|t| t.elapsed() < CLIENT_COOLDOWN)
        };
        let mut clients: Vec<&PlayerClient> = clients.iter().collect();
        // Stable sort: last successful, then original order, then clients in cooldown.
        clients.sort_by_key(|c| (cooling(c), health.last_ok.as_ref() != Some(&c.key)));
        clients
    }

    fn succeeded(
        &self,
        client: &PlayerClient,
    ) {
        let mut health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        health.last_ok = Some(client.key.clone());
        health.failed.remove(&client.key);
    }

    fn rejected(
        &self,
        client: &PlayerClient,
    ) {
        let mut health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        health.failed.insert(client.key.clone(), Instant::now());
        if health.last_ok.as_ref() == Some(&client.key) {
            health.last_ok = None;
        }
    }
}

/// What to say when a track does not play, from the least to the most telling.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Obstacle {
    /// The service could not be reached.
    Network(String),
    /// No address, or one that is not served.
    NoAudio,
    /// The addresses could not be read.
    Unsolved(String),
    Refused(String),
    /// A session is needed to prove we are not a robot.
    SignIn,
    /// Video reserved for adults: only an adult account session can play it.
    Age,
}

impl Obstacle {
    /// From the words of YouTube, or of `yt-dlp` repeating them.
    fn from_reason(reason: &str) -> Option<Self> {
        let has = |words: &str| reason.contains(words);
        if has("age-restricted") || has("confirm your age") || has("inappropriate for some users") {
            Some(Self::Age)
        } else if has("Sign in to confirm") {
            Some(Self::SignIn)
        } else {
            None
        }
    }

    fn from_answer(answer: &Unplayable) -> Self {
        match answer {
            Unplayable::NoDirectUrl => Self::NoAudio,
            Unplayable::Refused { status, reason } => {
                Self::from_reason(reason).unwrap_or_else(|| {
                    Self::Refused(if reason.is_empty() { status } else { reason }.clone())
                })
            }
        }
    }

    fn into_error(
        self,
        signed_in: bool,
    ) -> Error {
        Error::Other(match self {
            Self::Network(e) => return Error::Network(e),
            Self::NoAudio => "YouTube gave no audio for this track: try again later".into(),
            Self::Unsolved(e) => e,
            Self::Refused(reason) => format!("YouTube refuses this track: {reason}"),
            Self::SignIn if signed_in => {
                "YouTube asks for verification: sign in to YouTube Music again in Settings › \
                 Accounts"
                    .into()
            }
            Self::SignIn => {
                "YouTube asks for sign-in: connect YouTube Music in Settings › Accounts".into()
            }
            Self::Age if signed_in => {
                "Track restricted to adults on YouTube: the connected YouTube Music account \
                 is not verified as an adult (and no equivalent found on SoundCloud)"
                    .into()
            }
            Self::Age => {
                "Track restricted to adults on YouTube: connect an adult YouTube Music account \
                 in Settings › Accounts (no equivalent found on SoundCloud)"
                    .into()
            }
        })
    }
}

/// An address that comes with an advertisement only opens once its time has passed: about
/// five seconds when it can be skipped. As `yt-dlp` does, we wait, at most this long.
const ADVERT: Duration = Duration::from_secs(30);

/// Does an advertisement come before the video?
fn announces(response: &Value) -> bool {
    ["adPlacements", "adSlots"]
        .iter()
        .any(|name| response.get(name).and_then(Value::as_array).is_some_and(|ads| !ads.is_empty()))
}

/// Phones cannot run another program.
const YT_DLP_POSSIBLE: bool = !cfg!(any(target_os = "android", target_os = "ios"));

/// The audio stream of a video, to be opened.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Request<'a> {
    pub endpoints: &'a Endpoints,
    pub video_id: &'a str,
    pub visitor: Option<&'a str>,
    pub cookies: Option<&'a Cookies>,
}

impl Request<'_> {
    /// Application clients, then the television one, then `yt-dlp`.
    pub fn open(
        &self,
        clients: &ClientSource,
        health: &ClientHealth,
        solver: &Solver,
    ) -> Result<AudioSource> {
        let mut obstacle = match self.direct(&clients.list().clients, health) {
            Ok(source) => return Ok(source),
            Err(obstacle) => obstacle,
        };
        // Perhaps YouTube stopped serving them, and a newer list says which ones to ask. A
        // refused track is refused to all of them.
        if obstacle <= Obstacle::NoAudio && clients.refresh(RETRY_LIST) {
            match self.direct(&clients.list().clients, health) {
                Ok(source) => return Ok(source),
                Err(again) => obstacle = again,
            }
        }
        if let Some(runner) = crate::solver::runner()
            && let Some(ciphered) = &clients.list().ciphered
        {
            match self.ciphered(ciphered, solver, &*runner, &obstacle) {
                Ok(source) => return Ok(source),
                Err(other) => obstacle = obstacle.max(other),
            }
        }
        if YT_DLP_POSSIBLE {
            self.with_yt_dlp(obstacle)
        } else {
            Err(obstacle.into_error(self.cookies.is_some()))
        }
    }

    /// The television client alone.
    pub fn solved_only(
        &self,
        clients: &ClientSource,
        solver: &Solver,
    ) -> Result<AudioSource> {
        let runner = crate::solver::runner().ok_or(Error::ToolMissing("a JavaScript engine"))?;
        let list = clients.list();
        let ciphered = list.ciphered.as_ref().ok_or(Error::Unsupported("no such client"))?;
        self.ciphered(ciphered, solver, &*runner, &Obstacle::NoAudio)
            .map_err(|obstacle| obstacle.into_error(self.cookies.is_some()))
    }

    /// The first client that gives a direct address, if it is really served.
    fn direct(
        &self,
        clients: &[PlayerClient],
        health: &ClientHealth,
    ) -> std::result::Result<AudioSource, Obstacle> {
        let mut obstacle = None;
        for client in health.order(clients) {
            let met = match self.describe(client, None, None).map(|r| pick_format(&r)) {
                Ok(Ok(format)) if served(&format.url, format.length, &client.user_agent) => {
                    health.succeeded(client);
                    return Ok(source(&format.url, client));
                }
                // Address refused: this client goes after the others for a while.
                Ok(Ok(_)) => {
                    health.rejected(client);
                    Obstacle::NoAudio
                }
                Ok(Err(answer)) => Obstacle::from_answer(&answer),
                Err(e) => Obstacle::Network(e.to_string()),
            };
            obstacle = obstacle.max(Some(met));
        }
        Err(obstacle.unwrap_or(Obstacle::NoAudio))
    }

    /// The television client, first without the account: YouTube frowns upon accounts used
    /// by other applications, so ours is only shown when the track demands it.
    fn ciphered(
        &self,
        ciphered: &Ciphered,
        solver: &Solver,
        runner: &dyn ScriptRunner,
        before: &Obstacle,
    ) -> std::result::Result<AudioSource, Obstacle> {
        let mut obstacle = None;
        if *before < Obstacle::SignIn {
            match self.solved(ciphered, None, solver, runner) {
                Ok(source) => return Ok(source),
                Err(met) => obstacle = Some(met),
            }
        }
        if obstacle.as_ref().is_none_or(|met| *met >= Obstacle::SignIn)
            && let Some(cookies) = self.cookies
        {
            match self.solved(ciphered, Some(cookies), solver, runner) {
                Ok(source) => return Ok(source),
                // What the account is told counts more than what a stranger is.
                Err(met) => obstacle = Some(met),
            }
        }
        Err(obstacle.unwrap_or(Obstacle::NoAudio))
    }

    fn solved(
        &self,
        ciphered: &Ciphered,
        cookies: Option<&Cookies>,
        solver: &Solver,
        runner: &dyn ScriptRunner,
    ) -> std::result::Result<AudioSource, Obstacle> {
        let Ciphered { client, player } = ciphered;
        let unsolved = |e: Error| match e {
            Error::Network(e) => Obstacle::Network(e),
            e => Obstacle::Unsolved(e.to_string()),
        };
        let timestamp = solver.timestamp(self.endpoints, player).map_err(unsolved)?;
        let response = self
            .describe(client, Some(timestamp), cookies)
            .map_err(|e| Obstacle::Network(e.to_string()))?;
        let format =
            pick(&response, "signatureCipher").map_err(|answer| Obstacle::from_answer(&answer))?;
        let url = solver.address(self.endpoints, player, &format.url, runner).map_err(unsolved)?;
        let deadline = Instant::now() + if announces(&response) { ADVERT } else { Duration::ZERO };
        loop {
            if served(&url, format.length, &client.user_agent) {
                return Ok(source(&url, client));
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        solver.distrust();
        Err(Obstacle::NoAudio)
    }

    /// What `client` is told about the video. `timestamp` is the date of the player that
    /// will read the addresses.
    fn describe(
        &self,
        client: &PlayerClient,
        timestamp: Option<u64>,
        cookies: Option<&Cookies>,
    ) -> Result<Value> {
        let mut c = client.device.clone();
        for (key, value) in [
            ("clientName", client.name.as_str()),
            ("clientVersion", client.version.as_str()),
            ("userAgent", client.user_agent.as_str()),
            ("hl", "en"),
            ("gl", "US"),
        ] {
            c.insert(key.into(), value.into());
        }
        let mut headers = vec![
            ("User-Agent", client.user_agent.clone()),
            ("X-Youtube-Client-Name", client.id.clone()),
            ("X-Youtube-Client-Version", client.version.clone()),
        ];
        if let Some(v) = self.visitor {
            c.insert("visitorData".into(), v.into());
            headers.push(("X-Goog-Visitor-Id", v.to_owned()));
        }
        if let Some(cookies) = cookies {
            const SITE: &str = "https://www.youtube.com";
            headers.push(("Origin", SITE.to_owned()));
            headers.extend(session_headers(cookies, SITE));
        }
        let mut body = json!({
            "context": { "client": c },
            "videoId": self.video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        if let Some(timestamp) = timestamp {
            body["playbackContext"] = json!({ "contentPlaybackContext": {
                "html5Preference": "HTML5_PREF_WANTS", "signatureTimestamp": timestamp } });
        }
        let url = format!("{}/youtubei/v1/player?prettyPrint=false", self.endpoints.player);
        post_json(&url, &headers, &body)
    }

    fn with_yt_dlp(
        &self,
        obstacle: Obstacle,
    ) -> Result<AudioSource> {
        let signed_in = self.cookies.is_some();
        let answer = match yt_dlp(self.video_id, self.cookies, false) {
            // Nothing against the track itself: YouTube perhaps changed, and a newer yt-dlp
            // or newer scripts know how.
            Err(YtDlp::Failed(e))
                if Obstacle::from_reason(&e).is_none() && crate::ytdlp::may_renew() =>
            {
                crate::ytdlp::renew();
                // The first failure is told: an old yt-dlp refuses the option itself.
                yt_dlp(self.video_id, self.cookies, true).map_err(|_| YtDlp::Failed(e))
            }
            answer => answer,
        };
        match answer {
            Ok(source) => Ok(source),
            // It would not play it either without an account.
            Err(YtDlp::Missing) if obstacle == Obstacle::Age && !signed_in => {
                Err(obstacle.into_error(signed_in))
            }
            // The application then offers to install it (see `crate::ytdlp`).
            Err(YtDlp::Missing) => Err(Error::ToolMissing("yt-dlp")),
            Err(YtDlp::Failed(e)) => Err(match Obstacle::from_reason(&e) {
                Some(obstacle) => obstacle.into_error(signed_in),
                // No audio stream offered any more: too many requests from this address,
                // or stream reserved for the official player ("SABR"). Usually temporary.
                // An old yt-dlp, or one without a JavaScript runtime, ends the same way.
                None if e.contains("Requested format is not available")
                    || e.contains("no such option") =>
                {
                    Error::Other(
                        if crate::ytdlp::has_js_runtime() {
                            "YouTube gave no audio for this track: update the playback tools in \
                             Settings › Playback, or try again later"
                        } else {
                            "YouTube gave no audio for this track: install the playback tools in \
                             Settings › Playback (a JavaScript runtime is missing)"
                        }
                        .into(),
                    )
                }
                None => Error::Other(format!("yt-dlp: {e}")),
            }),
        }
    }
}

fn source(
    url: &str,
    client: &PlayerClient,
) -> AudioSource {
    AudioSource::Http {
        url: unthrottled(url),
        headers: vec![("User-Agent".into(), client.user_agent.clone())],
    }
}

/// True if the address serves the file to its end. When YouTube wants an anti-bot token, it
/// serves about the first megabyte and refuses the rest: only the last byte tells. A stream
/// of unknown length is asked for beyond that megabyte.
fn served(
    url: &str,
    length: Option<u64>,
    user_agent: &str,
) -> bool {
    let range = match length.or_else(|| length_in(url)) {
        Some(length) if length > 0 => format!("bytes={0}-{0}", length - 1),
        _ => "bytes=1500000-1500099".to_owned(),
    };
    crate::api::agent()
        .get(url)
        .header("User-Agent", user_agent)
        .header("Range", range)
        .call()
        .is_ok_and(|r| matches!(r.status().as_u16(), 206 | 416))
}

/// The length of the file, which googlevideo writes in its addresses.
fn length_in(url: &str) -> Option<u64> {
    url.split(['?', '&'])
        .find_map(|kv| kv.strip_prefix("clen="))
        .and_then(|v| v.parse().ok())
}

/// Time given to yt-dlp to find the stream address.
const YT_DLP_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug)]
enum YtDlp {
    Missing,
    Failed(String),
}

/// What `program --version` says, if it runs.
pub(crate) fn version_of(mut cmd: Command) -> Option<String> {
    cmd.arg("--version");
    let out = output_within(cmd, Duration::from_secs(10)).ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    out.status
        .success()
        .then(|| text.lines().next().unwrap_or_default().trim().to_owned())
}

/// The version of a program of the PATH, or of one at a given path.
pub(crate) fn program_version(program: impl AsRef<std::ffi::OsStr>) -> Option<String> {
    version_of(quiet(program))
}

/// True if `yt-dlp` responds in the PATH.
pub fn yt_dlp_available() -> bool {
    let mut cmd = command();
    cmd.arg("--version");
    output_within(cmd, Duration::from_secs(10)).is_ok_and(|o| o.status.success())
}

/// Launches the command and waits for its output, at most `limit`: beyond that, the
/// process is killed (a stuck yt-dlp does not freeze playback).
fn output_within(
    mut cmd: Command,
    limit: Duration,
) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child =
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // Outputs are read separately: a full pipe would block the process.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "yt-dlp stopped responding",
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok(std::process::Output {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

pub(crate) fn command() -> Command {
    // The copy installed by the application first, then the one on the PATH.
    let exe = crate::ytdlp::local_path()
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "yt-dlp".into());
    let mut cmd = quiet(exe);
    // UTF-8 messages even on a Windows console (otherwise "you�re").
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd
}

/// A program run in the background.
fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window that opens and closes.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// YouTube Music session cookies in Netscape format, which yt-dlp reads with
/// `--cookies`: without them, YouTube often blocks with "Sign in to
/// confirm you're not a bot".
fn netscape_cookies(cookies: &Cookies) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for kv in cookies.0.split(';') {
        let Some((name, value)) = kv.trim().split_once('=') else {
            continue;
        };
        if name.is_empty() || name.contains(['\t', '\n']) || value.contains(['\t', '\n']) {
            continue;
        }
        // Domain, subdomains, path, HTTPS only, expiry, name, value.
        out.push_str(&format!(".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{name}\t{value}\n"));
    }
    out
}

/// Temporary cookie file, deleted when it goes out of scope. It opens the person's account:
/// `tempfile` gives it a name nobody can guess and, on Unix, a mode that keeps others out.
fn cookie_file(cookies: &Cookies) -> Option<tempfile::TempPath> {
    let mut file = tempfile::Builder::new()
        .prefix("mixtape-ytdlp-")
        .suffix(".txt")
        .tempfile()
        .ok()?;
    std::io::Write::write_all(&mut file, netscape_cookies(cookies).as_bytes()).ok()?;
    // Closed: yt-dlp writes to it when it ends.
    Some(file.into_temp_path())
}

fn yt_dlp(
    video_id: &str,
    cookies: Option<&Cookies>,
    newest_scripts: bool,
) -> std::result::Result<AudioSource, YtDlp> {
    // ID passed alone after `--`: never interpreted as an option.
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let mut cmd = command();
    // Kept until yt-dlp ends, then deleted.
    let cookie_file = cookies.and_then(cookie_file);
    if let Some(path) = &cookie_file {
        cmd.arg("--cookies").arg(path);
    }
    // YouTube hides its formats behind JavaScript puzzles. yt-dlp only looks for Deno by
    // itself: the copy installed by the application is pointed out, and Node is allowed.
    if let Some(deno) = crate::ytdlp::runtime_path().filter(|p| p.is_file()) {
        let mut runtime = std::ffi::OsString::from("deno:");
        runtime.push(deno);
        cmd.arg("--js-runtimes").arg(runtime);
    }
    if newest_scripts {
        // Its own scripts, from their latest release, when they are newer than its copy.
        cmd.args(["--remote-components", "ejs:github"]);
    }
    cmd.args([
        "--js-runtimes",
        "node",
        "--no-warnings",
        "--no-playlist",
        "-f",
        // AAC first; then a picture with AAC sound, of which only the sound is read.
        "bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/best[ext=mp4][acodec^=mp4a]/bestaudio",
        "--print",
        "urls",
        "--",
        &url,
    ]);
    let output = output_within(cmd, YT_DLP_TIMEOUT).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => YtDlp::Missing,
        _ => YtDlp::Failed(e.to_string()),
    })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(YtDlp::Failed(err.lines().last().unwrap_or("failed").trim().to_owned()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let url = stdout
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("http"))
        .ok_or_else(|| YtDlp::Failed("no address returned".into()))?;
    Ok(AudioSource::Http { url: unthrottled(url), headers: Vec::new() })
}

/// Without a requested range, googlevideo limits the throughput to just above real time;
/// the decoder, which scans the whole MP4 container before playing, would then wait for
/// minutes. With `range` covering the file (`clen`), everything arrives at once.
pub fn unthrottled(url: &str) -> String {
    if url.contains("&range=") || url.contains("?range=") {
        return url.to_owned();
    }
    match length_in(url) {
        Some(n) if n > 0 => format!("{url}&range=0-{}", n - 1),
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_are_written_for_yt_dlp() {
        let c = Cookies("SAPISID=abc; __Secure-3PSID=x=y; bad; =v".into());
        let text = netscape_cookies(&c);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# Netscape HTTP Cookie File");
        assert_eq!(lines[1], ".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSAPISID\tabc");
        // The value keeps its "="; pieces without a name are ignored.
        assert!(lines[2].ends_with("\t__Secure-3PSID\tx=y"));
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn the_cookie_file_is_private_and_goes_away() {
        let cookies = Cookies("SAPISID=abc".into());
        let (one, two) = (cookie_file(&cookies).unwrap(), cookie_file(&cookies).unwrap());
        assert_ne!(one.to_path_buf(), two.to_path_buf());
        assert!(std::fs::read_to_string(&one).unwrap().contains("SAPISID\tabc"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&one).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let path = one.to_path_buf();
        drop(one);
        assert!(!path.exists());
    }

    #[test]
    fn picks_best_aac_with_url() {
        let r = json!({
            "playabilityStatus": {"status": "OK"},
            "streamingData": {"adaptiveFormats": [
                {"itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 160000, "url": "https://x/251"},
                {"itag": 139, "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"", "bitrate": 48000, "url": "https://x/139"},
                {"itag": 140, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "url": "https://x/140"},
                {"itag": 141, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 260000, "signatureCipher": "s=..."}
            ]}
        });
        assert_eq!(pick_format(&r).unwrap().itag, 140);
    }

    #[test]
    fn the_original_sound_goes_before_dubs_and_levelled_copies() {
        let sound = |url: &str, bitrate: u32, more: Value| {
            let mut f = json!({"itag": 140, "mimeType": "audio/mp4", "bitrate": bitrate,
                               "url": url, "contentLength": "42"});
            f.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            f
        };
        let r = json!({"streamingData": {"adaptiveFormats": [
            sound("dub", 140_000, json!({"audioTrack": {"audioIsDefault": false}})),
            sound("levelled", 131_000, json!({"audioTrack": {"audioIsDefault": true}, "isDrc": true})),
            sound("original", 130_000, json!({"audioTrack": {"audioIsDefault": true}})),
        ]}});
        let picked = pick_format(&r).unwrap();
        assert_eq!((picked.url.as_str(), picked.length), ("original", Some(42)));
    }

    #[test]
    fn a_picture_is_kept_for_its_sound_when_there_is_nothing_else() {
        let muxed = json!([
            {"itag": 22, "mimeType": "video/mp4; codecs=\"avc1, mp4a.40.2\"", "bitrate": 900, "url": "big"},
            {"itag": 18, "mimeType": "video/mp4; codecs=\"avc1, mp4a.40.2\"", "bitrate": 500, "url": "small"},
            {"itag": 1, "mimeType": "video/mp4; codecs=\"avc1\"", "bitrate": 1, "url": "silent"}]);
        let r = json!({"streamingData": {"formats": muxed, "adaptiveFormats": []}});
        assert_eq!(pick_format(&r).unwrap().url, "small");
        let sound = json!([{"itag": 140, "mimeType": "audio/mp4", "url": "sound"}]);
        let r = json!({"streamingData": {"formats": muxed, "adaptiveFormats": sound}});
        assert_eq!(pick_format(&r).unwrap().url, "sound");
    }

    #[test]
    fn clients_are_ordered_by_health() {
        // Two versions of the same application are told apart.
        let client = |key: &str| PlayerClient {
            key: key.into(),
            name: "VISIONOS".into(),
            id: "101".into(),
            version: "1".into(),
            user_agent: "a".into(),
            device: serde_json::Map::new(),
        };
        let clients = ["a", "b", "c"].map(client);
        let health = ClientHealth::default();
        let keys = || health.order(&clients).iter().map(|c| c.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(), ["a", "b", "c"]);
        // The last successful one goes first.
        health.succeeded(&clients[1]);
        assert_eq!(keys(), ["b", "a", "c"]);
        // A rejected client goes last, without being excluded.
        health.rejected(&clients[1]);
        assert_eq!(keys(), ["a", "c", "b"]);
        health.succeeded(&clients[1]);
        assert_eq!(keys()[0], "b");
    }

    #[test]
    fn the_most_telling_obstacle_is_reported() {
        let refused = |reason: &str| {
            Obstacle::from_answer(&Unplayable::Refused {
                status: "LOGIN_REQUIRED".into(),
                reason: reason.into(),
            })
        };
        let age = refused("Sign in to confirm your age");
        assert_eq!(age, Obstacle::Age);
        assert_eq!(refused("Sign in to confirm you\u{2019}re not a bot"), Obstacle::SignIn);
        assert_eq!(refused(""), Obstacle::Refused("LOGIN_REQUIRED".into()));
        assert!(age > Obstacle::NoAudio && Obstacle::NoAudio > Obstacle::Network("x".into()));
        assert!(age.into_error(false).to_string().contains("connect an adult"));
    }

    #[test]
    fn range_from_clen() {
        assert_eq!(
            unthrottled("https://g/v?a=1&clen=100&b=2"),
            "https://g/v?a=1&clen=100&b=2&range=0-99"
        );
        assert_eq!(unthrottled("https://g/v?range=0-5&clen=100"), "https://g/v?range=0-5&clen=100");
        assert_eq!(unthrottled("https://g/v?a=1"), "https://g/v?a=1");
    }

    #[test]
    fn refusal_and_cipher() {
        let refused =
            json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in"}});
        assert!(matches!(pick_format(&refused), Err(Unplayable::Refused { .. })));
        let cipher = json!({"playabilityStatus": {"status": "OK"}, "streamingData": {"adaptiveFormats": [
            {"itag": 140, "mimeType": "audio/mp4", "signatureCipher": "s=..."}]}});
        assert_eq!(pick_format(&cipher), Err(Unplayable::NoDirectUrl));
    }
}
