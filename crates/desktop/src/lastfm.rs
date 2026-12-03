//! Last.fm scrobbling.
//!
//! The user brings their own Last.fm API application (key and shared secret, created on
//! last.fm/api): Mixtape ships none. The password is only sent once, to obtain a session key
//! (`auth.getMobileSession`); neither is stored. The shared secret and the session key live in
//! the system vault, handled by the caller.
//!
//! Requests go through one thread, so playback never waits on the network. Scrobbles that fail
//! for network reasons are kept (up to [`MAX_PENDING`]) and sent with the next request.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use md5::{Digest, Md5};

const API: &str = "https://ws.audioscrobbler.com/2.0/";
/// Scrobbles waiting for the network, at most; the oldest are dropped first.
pub const MAX_PENDING: usize = 200;
/// Last.fm error code for a session that is no longer valid.
const INVALID_SESSION: i64 = 9;

/// What is needed to sign requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub api_key: String,
    pub shared_secret: String,
    pub session_key: String,
}

/// A connected account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub username: String,
    pub key: String,
}

/// A track to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scrobble {
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    pub duration_secs: Option<u32>,
    /// When it started, in seconds since the Unix epoch.
    pub timestamp: u64,
}

/// Request signature: MD5 of the parameters sorted by name, each name followed by its value,
/// then the shared secret. `format` and `callback` are not signed.
pub fn sign(
    params: &[(String, String)],
    shared_secret: &str,
) -> String {
    let mut sorted: Vec<&(String, String)> =
        params.iter().filter(|(k, _)| k != "format" && k != "callback").collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut hasher = Md5::new();
    for (k, v) in sorted {
        hasher.update(k.as_bytes());
        hasher.update(v.as_bytes());
    }
    hasher.update(shared_secret.as_bytes());
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Error reported by Last.fm.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ApiError {
    code: i64,
    message: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        // Last.fm explains its errors in the body of 4xx answers.
        .http_status_as_error(false)
        .build()
        .into()
}

/// One signed call. Network failures are `Err(None)`, errors from Last.fm `Err(Some(_))`.
fn call(
    mut params: Vec<(String, String)>,
    api_key: &str,
    shared_secret: &str,
) -> Result<serde_json::Value, Result<ApiError, String>> {
    params.push(("api_key".into(), api_key.into()));
    let signature = sign(&params, shared_secret);
    params.push(("api_sig".into(), signature));
    params.push(("format".into(), "json".into()));
    let text = agent()
        .post(API)
        .send_form(params.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .map_err(|e| Err(e.to_string()))?
        .body_mut()
        .read_to_string()
        .map_err(|e| Err(e.to_string()))?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| Err(e.to_string()))?;
    match json.get("error").and_then(serde_json::Value::as_i64) {
        Some(code) => Err(Ok(ApiError {
            code,
            message: json
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        })),
        None => Ok(json),
    }
}

fn describe(e: Result<ApiError, String>) -> String {
    match e {
        Ok(api) => format!("{} ({})", api.message, api.code),
        Err(network) => network,
    }
}

/// Exchanges the account name and password for a session key. Blocking.
pub fn authenticate(
    api_key: &str,
    shared_secret: &str,
    username: &str,
    password: &str,
) -> Result<Session, String> {
    let params = vec![
        ("method".to_owned(), "auth.getMobileSession".to_owned()),
        ("username".to_owned(), username.to_owned()),
        ("password".to_owned(), password.to_owned()),
    ];
    let json = call(params, api_key, shared_secret).map_err(describe)?;
    let session = json.get("session").ok_or("no session in the answer")?;
    let field = |name: &str| session.get(name).and_then(serde_json::Value::as_str);
    Ok(Session {
        username: field("name").unwrap_or(username).to_owned(),
        key: field("key").ok_or("no session key in the answer")?.to_owned(),
    })
}

fn track_params(
    method: &str,
    track: &Scrobble,
    session_key: &str,
    index: Option<usize>,
) -> Vec<(String, String)> {
    // `track.scrobble` takes several tracks as `artist[0]`, `track[0]`…; one is enough here.
    let name = |base: &str| match index {
        Some(i) => format!("{base}[{i}]"),
        None => base.to_owned(),
    };
    let mut params = vec![
        ("method".to_owned(), method.to_owned()),
        ("sk".to_owned(), session_key.to_owned()),
        (name("artist"), track.artist.clone()),
        (name("track"), track.title.clone()),
    ];
    if let Some(album) = &track.album {
        params.push((name("album"), album.clone()));
    }
    if let Some(d) = track.duration_secs {
        params.push((name("duration"), d.to_string()));
    }
    if index.is_some() {
        params.push((name("timestamp"), track.timestamp.to_string()));
    }
    params
}

/// What the worker thread is asked to do.
enum Job {
    NowPlaying(Scrobble),
    Scrobble(Scrobble),
    /// Credentials changed (or were removed).
    Reconfigure(Option<Credentials>),
}

/// Result of a request, for the interface to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Last.fm refused the session: the account must be connected again.
    SessionLost,
    Failed(String),
}

/// Handle on the scrobbling thread.
#[derive(Debug)]
pub struct Scrobbler {
    jobs: Sender<Job>,
    outcomes: Receiver<Outcome>,
}

impl Scrobbler {
    pub fn start(credentials: Option<Credentials>) -> Option<Self> {
        let (jobs, rx) = mpsc::channel::<Job>();
        let (out_tx, outcomes) = mpsc::channel::<Outcome>();
        std::thread::Builder::new()
            .name("mixtape-lastfm".into())
            .spawn(move || worker(&rx, &out_tx, credentials))
            .ok()?;
        Some(Self { jobs, outcomes })
    }

    pub fn reconfigure(
        &self,
        credentials: Option<Credentials>,
    ) {
        let _ = self.jobs.send(Job::Reconfigure(credentials));
    }

    pub fn now_playing(
        &self,
        track: Scrobble,
    ) {
        let _ = self.jobs.send(Job::NowPlaying(track));
    }

    pub fn scrobble(
        &self,
        track: Scrobble,
    ) {
        let _ = self.jobs.send(Job::Scrobble(track));
    }

    /// Next problem worth telling the user about, if any.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcomes.try_recv().ok()
    }
}

fn worker(
    jobs: &Receiver<Job>,
    outcomes: &Sender<Outcome>,
    mut credentials: Option<Credentials>,
) {
    let mut pending: VecDeque<Scrobble> = VecDeque::new();
    // One report per streak of failures: not one per track.
    let mut reported = false;
    for job in jobs {
        match job {
            Job::Reconfigure(c) => {
                credentials = c;
                pending.clear();
                reported = false;
                continue;
            }
            Job::Scrobble(track) => {
                pending.push_back(track);
                while pending.len() > MAX_PENDING {
                    pending.pop_front();
                }
            }
            Job::NowPlaying(track) => {
                if let Some(c) = &credentials {
                    let params =
                        track_params("track.updateNowPlaying", &track, &c.session_key, None);
                    // Purely informative: a failure is not worth a message.
                    let _ = call(params, &c.api_key, &c.shared_secret);
                }
            }
        }
        let Some(c) = credentials.clone() else {
            pending.clear();
            continue;
        };
        while let Some(track) = pending.front() {
            let params = track_params("track.scrobble", track, &c.session_key, Some(0));
            match call(params, &c.api_key, &c.shared_secret) {
                Ok(_) => {
                    pending.pop_front();
                    reported = false;
                }
                // The session is gone: nothing more can be sent until the user reconnects.
                Err(Ok(e)) if e.code == INVALID_SESSION => {
                    credentials = None;
                    pending.clear();
                    let _ = outcomes.send(Outcome::SessionLost);
                    break;
                }
                // Last.fm refuses this track (ignored, too old…): not worth retrying.
                Err(Ok(e)) => {
                    pending.pop_front();
                    tracing::debug!("scrobble refused: {} ({})", e.message, e.code);
                }
                // Network: kept for the next attempt.
                Err(Err(e)) => {
                    if !reported {
                        reported = true;
                        let _ = outcomes.send(Outcome::Failed(e));
                    }
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    #[test]
    fn signature_follows_the_documented_recipe() {
        // Sorted by name, `format` left out, secret appended; unsorted input gives the same.
        let p = params(&[
            ("token", "yyy"),
            ("format", "json"),
            ("method", "auth.getSession"),
            ("api_key", "xxx"),
        ]);
        assert_eq!(sign(&p, "zzz"), "75df1fdb6b738160924a52b1732fdde7");
    }

    #[test]
    fn scrobble_uses_indexed_names_and_a_timestamp() {
        let t = Scrobble {
            artist: "A".into(),
            title: "T".into(),
            album: Some("Al".into()),
            duration_secs: Some(200),
            timestamp: 1_700_000_000,
        };
        let p = track_params("track.scrobble", &t, "sk", Some(0));
        let names: Vec<&str> = p.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            names,
            [
                "method",
                "sk",
                "artist[0]",
                "track[0]",
                "album[0]",
                "duration[0]",
                "timestamp[0]"
            ]
        );
        let now = track_params("track.updateNowPlaying", &t, "sk", None);
        assert!(now.iter().all(|(k, _)| k != "timestamp" && !k.contains('[')));
    }
}
