//! Blocking HTTP calls to the SoundCloud APIs.

use std::time::{Duration, Instant};

use mixtape_provider::{AudioSource, Error, Result};
use serde::Deserialize;

use crate::model::{StreamChoice, Track};
use crate::util::{base64, percent_encode};

/// API addresses (overridable for tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    pub v2: String,
    pub official: String,
    pub token: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            v2: "https://api-v2.soundcloud.com".into(),
            official: "https://api.soundcloud.com".into(),
            token: "https://secure.soundcloud.com/oauth/token".into(),
        }
    }
}
/// Generic client: no information about the user.
const USER_AGENT: &str = "mixtape/0.1";

fn agent() -> ureq::Agent {
    mixtape_provider::http_agent(Duration::from_secs(20))
}

fn map_status(
    status: u16,
    url: &str,
) -> Error {
    match status {
        401 | 403 => Error::NotAuthenticated,
        404 => Error::NotFound(url.to_owned()),
        429 => Error::Network("SoundCloud is rate limiting requests, try again in a moment".into()),
        s => Error::Network(format!("SoundCloud responded with {s}")),
    }
}

fn get_json<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth: Option<&str>,
) -> Result<T> {
    let mut request = agent()
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json");
    if let Some(a) = auth {
        request = request.header("Authorization", a);
    }
    let mut response = request.call().map_err(|e| Error::Network(e.to_string()))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        // Hide the parameters (client_id) from the error message.
        return Err(map_status(status, url.split('?').next().unwrap_or(url)));
    }
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    serde_json::from_str(&text)
        .map_err(|e| Error::Other(format!("unreadable SoundCloud response: {e}")))
}

#[derive(Debug, Clone)]
pub struct Token {
    pub access: String,
    expires: Instant,
}

impl Token {
    pub fn is_expired(&self) -> bool {
        Instant::now() + Duration::from_secs(60) >= self.expires
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default = "default_expiry")]
    expires_in: u64,
}

fn default_expiry() -> u64 {
    3600
}

pub fn fetch_token(
    ep: &Endpoints,
    client_id: &str,
    client_secret: &str,
) -> Result<Token> {
    let basic = base64(format!("{client_id}:{client_secret}").as_bytes());
    let mut response = agent()
        .post(&ep.token)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .header("Authorization", &format!("Basic {basic}"))
        .send_form([("grant_type", "client_credentials")])
        .map_err(|e| Error::Network(e.to_string()))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(map_status(status, &ep.token));
    }
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    let token: TokenResponse = serde_json::from_str(&text)
        .map_err(|e| Error::Other(format!("unreadable SoundCloud token: {e}")))?;
    Ok(Token {
        access: token.access_token,
        expires: Instant::now() + Duration::from_secs(token.expires_in),
    })
}

/// Search response: a list, or a `{ collection }` page depending on the API.
#[derive(Deserialize)]
#[serde(untagged)]
enum Page {
    Collection { collection: Vec<Track> },
    List(Vec<Track>),
}

impl Page {
    fn tracks(self) -> Vec<Track> {
        match self {
            Page::Collection { collection } => collection,
            Page::List(l) => l,
        }
    }
}

pub fn official_search(
    ep: &Endpoints,
    auth: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let url = format!(
        "{}/tracks?q={}&limit={limit}&access=playable&linked_partitioning=true",
        ep.official,
        percent_encode(query)
    );
    Ok(get_json::<Page>(&url, Some(auth))?.tracks())
}

pub fn official_track(
    ep: &Endpoints,
    auth: &str,
    id: u64,
) -> Result<Track> {
    get_json(&format!("{}/tracks/{id}", ep.official), Some(auth))
}

#[derive(Deserialize)]
struct Streams {
    http_mp3_128_url: Option<String>,
    hls_mp3_128_url: Option<String>,
    hls_aac_160_url: Option<String>,
}

/// Official API stream addresses require authorization and redirect to the CDN:
/// we follow the redirect ourselves so the token is not sent to the CDN.
fn follow_once(
    url: &str,
    auth: &str,
) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let response = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Authorization", auth)
        .call()
        .map_err(|e| Error::Network(e.to_string()))?;
    let status = response.status().as_u16();
    match status {
        300..=399 => response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| Error::Network("redirect without an address".into())),
        200..=299 => Ok(url.to_owned()),
        s => Err(map_status(s, url)),
    }
}

pub fn official_stream(
    ep: &Endpoints,
    auth: &str,
    id: u64,
) -> Result<AudioSource> {
    let streams: Streams = get_json(&format!("{}/tracks/{id}/streams", ep.official), Some(auth))?;
    if let Some(u) = streams.http_mp3_128_url {
        return Ok(AudioSource::Http { url: follow_once(&u, auth)?, headers: Vec::new() });
    }
    let (u, container) = match (streams.hls_mp3_128_url, streams.hls_aac_160_url) {
        (Some(u), _) => (u, "mp3"),
        (None, Some(u)) => (u, "m4a"),
        (None, None) => return Err(Error::Unsupported("no playable stream for this track")),
    };
    Ok(AudioSource::Hls {
        url: follow_once(&u, auth)?,
        headers: Vec::new(),
        container: Some(container.into()),
    })
}

pub fn v2_search(
    ep: &Endpoints,
    client_id: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let url = format!(
        "{}/search/tracks?q={}&limit={limit}&client_id={}",
        ep.v2,
        percent_encode(query),
        percent_encode(client_id)
    );
    Ok(get_json::<Page>(&url, None)?.tracks())
}

pub fn v2_track(
    ep: &Endpoints,
    client_id: &str,
    id: u64,
) -> Result<Track> {
    get_json(&format!("{}/tracks/{id}?client_id={}", ep.v2, percent_encode(client_id)), None)
}

#[derive(Deserialize)]
struct StreamUrl {
    url: String,
}

pub fn v2_stream(
    client_id: &str,
    track: &Track,
    choice: &StreamChoice,
) -> Result<AudioSource> {
    let mut url = format!("{}?client_id={}", choice.url, percent_encode(client_id));
    if let Some(auth) = &track.track_authorization {
        url.push_str(&format!("&track_authorization={}", percent_encode(auth)));
    }
    let StreamUrl { url } = get_json(&url, None)?;
    Ok(if choice.hls {
        AudioSource::Hls {
            url,
            headers: Vec::new(),
            container: Some(choice.container.into()),
        }
    } else {
        AudioSource::Http { url, headers: Vec::new() }
    })
}
