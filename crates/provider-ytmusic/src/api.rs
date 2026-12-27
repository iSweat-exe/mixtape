//! HTTP calls to YouTube Music's internal web API ("InnerTube") (blocking).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_provider::{Error, Result};
use serde_json::{Value, json};

use crate::scripts::SolverReleases;

/// API addresses (overridable for tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    /// `https://music.youtube.com`: search, pages, library.
    pub music: String,
    /// `https://www.youtube.com`: stream description (`player`).
    pub player: String,
    /// The signed list of clients (see `clients`), or `None` to use the built-in one.
    pub clients: Option<String>,
    /// The releases of the scripts that read YouTube's player (see `scripts`), or `None` to
    /// use the built-in ones.
    pub solver: Option<SolverReleases>,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            music: "https://music.youtube.com".into(),
            player: "https://www.youtube.com".into(),
            clients: Some(crate::clients::PUBLISHED.into()),
            solver: Some(SolverReleases::default()),
        }
    }
}

/// YouTube Music "web" client, the website's one.
const WEB_REMIX_VERSION: &str = "1.20250219.01.00";
const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const ORIGIN: &str = "https://music.youtube.com";

/// Search filters (the website's `params` parameter).
pub const FILTER_SONGS: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";
/// "Podcasts" search filter: the shows.
pub const FILTER_PODCASTS: &str = "EgWKAQJQAWoKEAkQChAFEAMQBA%3D%3D";
/// "Episodes" search filter.
pub const FILTER_EPISODES: &str = "EgWKAQJIAWoKEAkQChAFEAMQBA%3D%3D";
/// "Artists" search filter.
pub const FILTER_ARTISTS: &str = "EgWKAQIgAWoMEA4QChADEAQQCRAF";

/// Google session: cookies from the sign-in browser.
#[derive(Clone, PartialEq, Eq)]
pub struct Cookies(pub String);

impl std::fmt::Debug for Cookies {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("Cookies(..)")
    }
}

/// Where a Google sign-in starts, to come back to YouTube Music once done.
pub const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
/// The site whose cookies make the session.
pub const MUSIC_URL: &str = "https://music.youtube.com";
/// Cookies kept: the rest (preferences, measurements) would needlessly enlarge what goes
/// to the keystore.
const SESSION: &[&str] = &[
    "SID",
    "HSID",
    "SSID",
    "APISID",
    "SAPISID",
    "__Secure-1PSID",
    "__Secure-3PSID",
    "__Secure-1PAPISID",
    "__Secure-3PAPISID",
    "__Secure-1PSIDTS",
    "__Secure-3PSIDTS",
    "__Secure-1PSIDCC",
    "__Secure-3PSIDCC",
    "SIDCC",
    "LOGIN_INFO",
];

impl Cookies {
    /// The session held by a `Cookie` header (`a=1; b=2`), or `None` when it is not the
    /// one of a signed-in account.
    pub fn session(header: &str) -> Option<Self> {
        let header = header.trim();
        let header = header.strip_prefix("Cookie:").unwrap_or(header);
        let kept: Vec<&str> = header
            .split(';')
            .map(str::trim)
            .filter(|pair| pair.split_once('=').is_some_and(|(name, _)| SESSION.contains(&name)))
            .collect();
        let cookies = Self(kept.join("; "));
        (cookies.is_valid() && cookies.get("SID").is_some()).then_some(cookies)
    }

    fn get(
        &self,
        name: &str,
    ) -> Option<&str> {
        self.0.split(';').find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == name).then_some(v)
        })
    }

    /// True if the cookies allow calling the API on behalf of the account.
    pub fn is_valid(&self) -> bool {
        self.sapisid().is_some()
    }

    fn sapisid(&self) -> Option<&str> {
        self.get("__Secure-3PAPISID").or_else(|| self.get("SAPISID"))
    }

    /// `Authorization` header expected by the site at `origin`:
    /// `SAPISIDHASH ts_sha1(ts sapisid origin)`.
    pub fn authorization(
        &self,
        origin: &str,
        now_secs: u64,
    ) -> Option<String> {
        let sapisid = self.sapisid()?;
        let digest = sha1_smol::Sha1::from(format!("{now_secs} {sapisid} {origin}"))
            .digest()
            .to_string();
        Some(format!("SAPISIDHASH {now_secs}_{digest}"))
    }
}

/// Headers that make a call to the site at `origin` on behalf of the account.
pub fn session_headers(
    cookies: &Cookies,
    origin: &str,
) -> Vec<(&'static str, String)> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut headers = vec![
        ("Cookie", cookies.0.clone()),
        ("X-Goog-AuthUser", "0".to_owned()),
        ("X-Origin", origin.to_owned()),
    ];
    headers.extend(cookies.authorization(origin, now).map(|a| ("Authorization", a)));
    headers
}

pub fn agent() -> ureq::Agent {
    mixtape_provider::http_agent(Duration::from_secs(20))
}

fn map_status(status: u16) -> Error {
    match status {
        401 | 403 => Error::NotAuthenticated,
        404 => Error::NotFound("YouTube Music".into()),
        429 => Error::Network("YouTube is rate limiting requests, try again in a moment".into()),
        s => Error::Network(format!("YouTube Music responded with {s}")),
    }
}

pub fn post_json(
    url: &str,
    headers: &[(&str, String)],
    body: &Value,
) -> Result<Value> {
    let mut request = agent()
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json");
    for (k, v) in headers {
        request = request.header(*k, v.as_str());
    }
    let mut response = request.send(body.to_string()).map_err(|e| Error::Network(e.to_string()))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(map_status(status));
    }
    let text = response
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    serde_json::from_str(&text)
        .map_err(|e| Error::Other(format!("unreadable YouTube Music response: {e}")))
}

/// Call to music.youtube.com's web client.
pub fn music_call(
    endpoints: &Endpoints,
    cookies: Option<&Cookies>,
    visitor: Option<&str>,
    method: &str,
    extra: Value,
) -> Result<Value> {
    let mut client = json!({
        "clientName": "WEB_REMIX",
        "clientVersion": WEB_REMIX_VERSION,
        "hl": "fr",
        "gl": "FR",
    });
    if let Some(v) = visitor {
        client["visitorData"] = json!(v);
    }
    let mut body = json!({ "context": { "client": client, "user": {} } });
    if let (Value::Object(b), Value::Object(e)) = (&mut body, extra) {
        b.extend(e);
    }
    let mut headers = vec![
        ("User-Agent", WEB_UA.to_owned()),
        ("Origin", ORIGIN.to_owned()),
        ("Referer", format!("{ORIGIN}/")),
        ("X-Youtube-Client-Name", "67".to_owned()),
        ("X-Youtube-Client-Version", WEB_REMIX_VERSION.to_owned()),
    ];
    if let Some(v) = visitor {
        headers.push(("X-Goog-Visitor-Id", v.to_owned()));
    }
    if let Some(c) = cookies {
        headers.extend(session_headers(c, ORIGIN));
    }
    let url = format!("{}/youtubei/v1/{method}?prettyPrint=false", endpoints.music);
    post_json(&url, &headers, &body)
}

/// `visitorData` returned by the service, to reuse in following calls.
pub fn visitor_data(response: &Value) -> Option<String> {
    response
        .pointer("/responseContext/visitorData")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Does the service say the request comes from a signed-in account?
/// (`responseContext.serviceTrackingParams[].params[]`: `logged_in` = `"1"` or `"0"`).
pub fn logged_in(response: &Value) -> Option<bool> {
    response
        .pointer("/responseContext/serviceTrackingParams")?
        .as_array()?
        .iter()
        .filter_map(|s| s.get("params")?.as_array())
        .flatten()
        .find(|p| p.get("key").and_then(Value::as_str) == Some("logged_in"))
        .and_then(|p| p.get("value")?.as_str())
        .map(|v| v == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logged_in_flag() {
        let r = json!({"responseContext": {"serviceTrackingParams": [
            {"service": "GFEEDBACK", "params": [{"key": "logged_in", "value": "1"}]}]}});
        assert_eq!(logged_in(&r), Some(true));
        let r = json!({"responseContext": {"serviceTrackingParams": [
            {"params": [{"key": "logged_in", "value": "0"}]}]}});
        assert_eq!(logged_in(&r), Some(false));
        assert_eq!(logged_in(&json!({})), None);
    }

    #[test]
    fn sapisid_hash() {
        let c = Cookies("PREF=x; SAPISID=abc; other=1".into());
        let a = c.authorization(ORIGIN, 1700000000).unwrap();
        let expected = sha1_smol::Sha1::from("1700000000 abc https://music.youtube.com")
            .digest()
            .to_string();
        assert_eq!(a, format!("SAPISIDHASH 1700000000_{expected}"));
        assert!(!Cookies("PREF=x".into()).is_valid());
    }

    #[test]
    fn a_session_keeps_only_what_signs_in() {
        let session = Cookies::session("Cookie: PREF=x; SID=a; SAPISID=b;LOGIN_INFO=c").unwrap();
        assert_eq!(session.0, "SID=a; SAPISID=b; LOGIN_INFO=c");
        assert!(Cookies::session("SAPISID=b").is_none());
        assert!(Cookies::session("not cookies").is_none());
    }
}
