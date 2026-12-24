//! Audio stream of a video.
//!
//! We ask for the stream description (`player`) with application clients that return
//! direct addresses. visionOS first: in November 2026, it is the only one for which
//! googlevideo serves the whole file without an anti-bot token (same choice as ytm-rs
//! and yt-dlp's `visionos` client). The Android VR and iOS clients remain as fallbacks,
//! before `yt-dlp` (4 to 5 s per track). We decrypt no signature: when no client gives a
//! direct address, we hand over to `yt-dlp`, if it is installed (optional external
//! fallback, never bundled).

use std::process::Command;
use std::time::Duration;

use mixtape_provider::{AudioSource, Error, Result};
use serde_json::{Value, json};

use crate::api::{Endpoints, post_json};

const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Application client used for the `player` request.
#[derive(Debug, Clone, Copy)]
struct PlayerClient {
    name: &'static str,
    id: &'static str,
    version: &'static str,
    user_agent: &'static str,
    extra: fn() -> Value,
}

const CLIENTS: &[PlayerClient] = &[
    PlayerClient {
        name: "VISIONOS",
        id: "101",
        version: "1.02",
        user_agent: VISIONOS_UA,
        extra: || {
            json!({ "deviceMake": "Apple", "deviceModel": "RealityDevice17,1",
                    "userAgent": VISIONOS_UA, "osName": "visionOS", "osVersion": "26.5.23O471" })
        },
    },
    PlayerClient {
        name: "ANDROID_VR",
        id: "28",
        version: "1.65.10",
        user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        extra: || {
            json!({ "deviceMake": "Oculus", "deviceModel": "Quest 3", "androidSdkVersion": 32,
                    "osName": "Android", "osVersion": "12L" })
        },
    },
    PlayerClient {
        name: "IOS",
        id: "5",
        version: "21.26.4",
        user_agent: "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        extra: || {
            json!({ "deviceMake": "Apple", "deviceModel": "iPhone16,2",
                    "osName": "iPhone", "osVersion": "18.3.2.22D82" })
        },
    },
];

/// Audio format kept from a `player` response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    pub itag: u64,
    pub url: String,
    pub mime: String,
    pub bitrate: u64,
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
    let formats = response
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    formats
        .iter()
        .filter_map(|f| {
            let mime = f.get("mimeType")?.as_str()?;
            if !mime.starts_with("audio/mp4") {
                return None;
            }
            Some(Format {
                itag: f.get("itag").and_then(Value::as_u64).unwrap_or(0),
                url: f.get("url")?.as_str()?.to_owned(),
                mime: mime.to_owned(),
                bitrate: f.get("bitrate").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .max_by_key(|f| f.bitrate)
        .ok_or(Unplayable::NoDirectUrl)
}

/// Time during which a client whose address was refused goes after the others.
const CLIENT_COOLDOWN: Duration = Duration::from_secs(180);

/// Memory of application clients: the one that succeeded last is tried first, those
/// whose address was just refused (anti-bot token) go after. Avoids repeating, track
/// after track, the same doomed attempts.
#[derive(Debug, Default)]
pub struct ClientHealth {
    inner: std::sync::Mutex<Health>,
}

#[derive(Debug, Default)]
struct Health {
    last_ok: Option<&'static str>,
    failed: std::collections::HashMap<&'static str, std::time::Instant>,
}

impl ClientHealth {
    /// Clients in trial order. None is ever excluded: while cooling down, a client only
    /// goes last.
    fn order(&self) -> Vec<PlayerClient> {
        let health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let cooling = |c: &PlayerClient| {
            health.failed.get(c.name).is_some_and(|t| t.elapsed() < CLIENT_COOLDOWN)
        };
        let mut clients: Vec<PlayerClient> = CLIENTS.to_vec();
        // Stable sort: last successful, then original order, then clients in cooldown.
        clients.sort_by_key(|c| (cooling(c), health.last_ok != Some(c.name)));
        clients
    }

    fn succeeded(
        &self,
        client: &PlayerClient,
    ) {
        let mut health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        health.last_ok = Some(client.name);
        health.failed.remove(client.name);
    }

    fn rejected(
        &self,
        client: &PlayerClient,
    ) {
        let mut health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        health.failed.insert(client.name, std::time::Instant::now());
        if health.last_ok == Some(client.name) {
            health.last_ok = None;
        }
    }
}

/// Audio stream of a video: application clients, then `yt-dlp`.
pub fn open(
    endpoints: &Endpoints,
    video_id: &str,
    visitor: Option<&str>,
    cookies: Option<&crate::api::Cookies>,
    health: &ClientHealth,
) -> Result<AudioSource> {
    for client in &health.order() {
        let mut c = json!({
            "clientName": client.name,
            "clientVersion": client.version,
            "hl": "en",
            "gl": "US",
        });
        if let (Value::Object(c), Value::Object(e)) = (&mut c, (client.extra)()) {
            c.extend(e);
        }
        if let Some(v) = visitor {
            c["visitorData"] = json!(v);
        }
        let body = json!({
            "context": { "client": c },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let mut headers = vec![
            ("User-Agent", client.user_agent.to_owned()),
            ("X-Youtube-Client-Name", client.id.to_owned()),
            ("X-Youtube-Client-Version", client.version.to_owned()),
        ];
        if let Some(v) = visitor {
            headers.push(("X-Goog-Visitor-Id", v.to_owned()));
        }
        let url = format!("{}/youtubei/v1/player?prettyPrint=false", endpoints.player);
        match post_json(&url, &headers, &body).map(|r| pick_format(&r)) {
            // YouTube often cuts these addresses (anti-bot token required beyond the first
            // megabyte, or from the first request): we check before.
            Ok(Ok(format)) if direct_url_works(&format.url, client.user_agent) => {
                health.succeeded(client);
                return Ok(AudioSource::Http {
                    url: unthrottled(&format.url),
                    headers: vec![("User-Agent".into(), client.user_agent.into())],
                });
            }
            // Address refused: this client goes after the others for a while.
            Ok(Ok(_)) => health.rejected(client),
            // Video refused or error response: next client, then `yt-dlp`.
            Ok(Err(_)) | Err(_) => {}
        }
    }
    match yt_dlp(video_id, cookies) {
        Ok(source) => Ok(source),
        // The application then offers to install it (see `crate::ytdlp`).
        Err(YtDlp::Missing) => Err(Error::ToolMissing("yt-dlp")),
        // YouTube requires a session to prove we are not a robot.
        Err(YtDlp::Failed(e)) if e.contains("Sign in to confirm") && !e.contains("your age") => {
            Err(Error::Other(if cookies.is_some() {
                "YouTube asks for verification: sign in to YouTube Music again in Settings › Accounts".into()
            } else {
                "YouTube asks for sign-in: connect YouTube Music in Settings › Accounts".into()
            }))
        }
        // Video reserved for adults: only an adult account session can play it.
        Err(YtDlp::Failed(e)) if e.contains("age-restricted") || e.contains("confirm your age") => {
            Err(Error::Other(if cookies.is_some() {
                "Track restricted to adults on YouTube: the connected YouTube Music account \
                 is not verified as an adult (and no equivalent found on SoundCloud)"
                    .into()
            } else {
                "Track restricted to adults on YouTube: connect an adult YouTube Music account \
                 in Settings › Accounts (no equivalent found on SoundCloud)"
                    .into()
            }))
        }
        // No audio stream offered any more: too many requests from this address,
        // or stream reserved for the official player ("SABR"). Usually temporary.
        // An old yt-dlp, or one without a JavaScript runtime, ends the same way.
        Err(YtDlp::Failed(e))
            if e.contains("Requested format is not available") || e.contains("no such option") =>
        {
            Err(Error::Other(
                if crate::ytdlp::has_js_runtime() {
                    "YouTube gave no audio for this track: update the playback tools in \
                     Settings › Playback, or try again later"
                } else {
                    "YouTube gave no audio for this track: install the playback tools in \
                     Settings › Playback (a JavaScript runtime is missing)"
                }
                .into(),
            ))
        }
        Err(YtDlp::Failed(e)) => Err(Error::Other(format!("yt-dlp: {e}"))),
    }
}

/// True if the address serves the file beyond the first megabyte. An address
/// refused right away also fails: one request instead of two.
fn direct_url_works(
    url: &str,
    user_agent: &str,
) -> bool {
    crate::api::agent()
        .get(url)
        .header("User-Agent", user_agent)
        .header("Range", "bytes=1500000-1500099")
        .call()
        .is_ok_and(|r| matches!(r.status().as_u16(), 206 | 416))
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
    let deadline = std::time::Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if std::time::Instant::now() >= deadline {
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
fn netscape_cookies(cookies: &crate::api::Cookies) -> String {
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

/// Temporary cookie file, deleted when it goes out of scope.
struct CookieFile(std::path::PathBuf);

impl CookieFile {
    fn write(cookies: &crate::api::Cookies) -> Option<Self> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path =
            std::env::temp_dir().join(format!("mixtape-ytdlp-{}-{nonce}.txt", std::process::id()));
        std::fs::write(&path, netscape_cookies(cookies)).ok()?;
        Some(Self(path))
    }
}

impl Drop for CookieFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn yt_dlp(
    video_id: &str,
    cookies: Option<&crate::api::Cookies>,
) -> std::result::Result<AudioSource, YtDlp> {
    // ID passed alone after `--`: never interpreted as an option.
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let mut cmd = command();
    // Kept until yt-dlp ends, then deleted.
    let cookie_file = cookies.and_then(CookieFile::write);
    if let Some(f) = &cookie_file {
        cmd.arg("--cookies").arg(&f.0);
    }
    // YouTube hides its formats behind JavaScript puzzles. yt-dlp only looks for Deno by
    // itself: the copy installed by the application is pointed out, and Node is allowed.
    if let Some(deno) = crate::ytdlp::runtime_path().filter(|p| p.is_file()) {
        let mut runtime = std::ffi::OsString::from("deno:");
        runtime.push(deno);
        cmd.arg("--js-runtimes").arg(runtime);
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
    let clen = url
        .split(['?', '&'])
        .find_map(|kv| kv.strip_prefix("clen="))
        .and_then(|v| v.parse::<u64>().ok());
    match clen {
        Some(n) if n > 0 => format!("{url}&range=0-{}", n - 1),
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_are_written_for_yt_dlp() {
        let c = crate::api::Cookies("SAPISID=abc; __Secure-3PSID=x=y; bad; =v".into());
        let text = netscape_cookies(&c);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# Netscape HTTP Cookie File");
        assert_eq!(lines[1], ".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSAPISID\tabc");
        // The value keeps its "="; pieces without a name are ignored.
        assert!(lines[2].ends_with("\t__Secure-3PSID\tx=y"));
        assert_eq!(lines.len(), 3);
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
    fn clients_are_ordered_by_health() {
        let health = ClientHealth::default();
        let names = |h: &ClientHealth| h.order().iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names(&health), ["VISIONOS", "ANDROID_VR", "IOS"]);
        // The last successful one goes first.
        health.succeeded(&CLIENTS[1]);
        assert_eq!(names(&health), ["ANDROID_VR", "VISIONOS", "IOS"]);
        // A rejected client goes last, without being excluded.
        health.rejected(&CLIENTS[1]);
        assert_eq!(names(&health), ["VISIONOS", "IOS", "ANDROID_VR"]);
        health.succeeded(&CLIENTS[1]);
        assert_eq!(names(&health)[0], "ANDROID_VR");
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
