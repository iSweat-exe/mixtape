//! OAuth "authorization code" sign-in with PKCE, without an application secret.
//!
//! The Spotify consent page opens in the browser, then we wait for the redirect to a
//! small local server (`http://127.0.0.1:<port>/<path>`). The same code serves both
//! sign-ins: the Web API (the user's Client ID) and playback (librespot's client).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mixtape_provider::{Error, Result};
use rand::Rng;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const AUTHORIZE_URL: &str = "https://accounts.spotify.com/authorize";
pub(crate) const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
/// Time given to the user to sign in in the browser.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

/// Access token and refresh token.
#[derive(Clone)]
pub struct Token {
    pub access: String,
    pub refresh: String,
    pub expires_at: Instant,
}

impl std::fmt::Debug for Token {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Token")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl Token {
    /// Expired, or about to be.
    pub fn stale(&self) -> bool {
        Instant::now() + Duration::from_secs(60) >= self.expires_at
    }
}

/// OAuth client and redirect address registered with Spotify.
#[derive(Debug, Clone, Copy)]
pub struct Client<'a> {
    pub client_id: &'a str,
    pub port: u16,
    pub path: &'a str,
}

impl Client<'_> {
    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port, self.path)
    }
}

/// Response of `api/token`.
#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// Error returned by `api/token` (`invalid_grant`...).
#[derive(Deserialize)]
struct TokenError {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

pub(crate) fn agent() -> ureq::Agent {
    mixtape_provider::http_agent(Duration::from_secs(20))
}

/// Random string from the URL unreserved alphabet.
fn random_string(len: usize) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut rng = rand::rng();
    (0..len)
        .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
        .collect()
}

/// PKCE challenge (S256) for a verifier.
pub(crate) fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub(crate) use mixtape_provider::percent_encode as encode;

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Query parameters of the request (`/path?a=1&b=2`).
fn query_param(
    target: &str,
    key: &str,
) -> Option<String> {
    let query = target.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == key).then(|| decode(v))
    })
}

/// Consent page address.
pub(crate) fn authorize_url(
    client: &Client<'_>,
    scopes: &[&str],
    challenge: &str,
    state: &str,
) -> String {
    format!(
        "{AUTHORIZE_URL}?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        encode(client.client_id),
        encode(&client.redirect_uri()),
        challenge,
        state,
        encode(&scopes.join(" ")),
    )
}

const PAGE_OK: &str = "<!doctype html><meta charset=utf-8><title>Mixtape</title>\
<body style=\"font-family:system-ui;background:#141210;color:#f3ede4;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=\"text-align:center\"><h2>Sign-in complete</h2><p>You can close this tab and return to Mixtape.</p></div>";
const PAGE_ERR: &str = "<!doctype html><meta charset=utf-8><title>Mixtape</title>\
<body style=\"font-family:system-ui;background:#141210;color:#f3ede4;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=\"text-align:center\"><h2>Sign-in refused</h2><p>Return to Mixtape to try again.</p></div>";

fn respond(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
}

/// What the redirect brought back.
enum Callback {
    Code(String),
    Denied(String),
    /// Other request (favicon, unexpected state): keep waiting.
    Ignored,
}

fn read_callback(
    mut stream: TcpStream,
    path: &str,
    state: &str,
) -> Callback {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return Callback::Ignored;
    }
    let target = line.split_whitespace().nth(1).unwrap_or("");
    if target.split('?').next() != Some(path) {
        respond(&mut stream, "404 Not Found", "");
        return Callback::Ignored;
    }
    if query_param(target, "state").as_deref() != Some(state) {
        respond(&mut stream, "400 Bad Request", PAGE_ERR);
        return Callback::Ignored;
    }
    if let Some(code) = query_param(target, "code") {
        respond(&mut stream, "200 OK", PAGE_OK);
        return Callback::Code(code);
    }
    respond(&mut stream, "200 OK", PAGE_ERR);
    Callback::Denied(query_param(target, "error").unwrap_or_else(|| "access_denied".into()))
}

/// Opens the consent page and waits for the code. Blocking: run in the
/// background. `cancel` interrupts the wait.
pub fn authorize(
    client: &Client<'_>,
    scopes: &[&str],
    cancel: &AtomicBool,
    open_url: crate::OpenUrl<'_>,
) -> Result<Token> {
    let listener = TcpListener::bind(("127.0.0.1", client.port)).map_err(|e| {
        Error::Other(format!("port {} unavailable for Spotify sign-in: {e}", client.port))
    })?;
    listener.set_nonblocking(true).map_err(|e| Error::Other(e.to_string()))?;

    let verifier = random_string(96);
    let state = random_string(24);
    let url = authorize_url(client, scopes, &challenge(&verifier), &state);
    open_url(&url).map_err(|e| Error::Other(format!("could not open the browser: {e}")))?;

    let deadline = Instant::now() + LOGIN_TIMEOUT;
    let code = loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Other("sign-in cancelled".into()));
        }
        if Instant::now() >= deadline {
            return Err(Error::Other("sign-in timed out".into()));
        }
        match listener.accept() {
            Ok((stream, _)) => match read_callback(stream, client.path, &state) {
                Callback::Code(code) => break code,
                Callback::Denied(reason) => {
                    return Err(Error::Other(format!("sign-in refused ({reason})")));
                }
                Callback::Ignored => {}
            },
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(Error::Other(e.to_string())),
        }
    };
    drop(listener);

    let redirect = client.redirect_uri();
    request_token(
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("client_id", client.client_id),
            ("code_verifier", &verifier),
        ],
        None,
    )
}

/// New access token from the refresh token. Spotify may return a new one:
/// otherwise we keep the old one.
pub fn refresh(
    client_id: &str,
    refresh_token: &str,
) -> Result<Token> {
    request_token(
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", client_id),
        ],
        Some(refresh_token),
    )
}

fn request_token(
    form: &[(&str, &str)],
    previous_refresh: Option<&str>,
) -> Result<Token> {
    let mut response = agent()
        .post(TOKEN_URL)
        .header("Accept", "application/json")
        .send_form(form.iter().copied())
        .map_err(|e| Error::Network(e.to_string()))?;
    let status = response.status().as_u16();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(match serde_json::from_str::<TokenError>(&text) {
            // Refresh token revoked or expired: the user must sign in again.
            Ok(e) if e.error == "invalid_grant" => Error::NotAuthenticated,
            Ok(e) => Error::Other(format!(
                "Spotify refused the sign-in: {}",
                e.error_description.unwrap_or(e.error)
            )),
            Err(_) => Error::Network(format!("Spotify responded with {status}")),
        });
    }
    let token: TokenResponse = serde_json::from_str(&text)
        .map_err(|e| Error::Other(format!("unreadable Spotify token: {e}")))?;
    let refresh = token
        .refresh_token
        .or_else(|| previous_refresh.map(str::to_owned))
        .unwrap_or_default();
    Ok(Token {
        access: token.access_token,
        refresh,
        expires_at: Instant::now() + Duration::from_secs(token.expires_in.unwrap_or(3600)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc_7636() {
        // Example from appendix B of RFC 7636.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let v = random_string(96);
        assert_eq!(v.len(), 96);
        assert!(v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b)));
    }

    #[test]
    fn builds_authorize_url() {
        let client = Client { client_id: "abc", port: 8899, path: "/callback" };
        let url = authorize_url(&client, &["a-b", "c"], "CH", "ST");
        assert!(url.starts_with(AUTHORIZE_URL));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8899%2Fcallback"));
        assert!(url.contains("scope=a-b%20c"));
        assert!(url.contains("code_challenge=CH&state=ST"));
    }

    #[test]
    fn reads_query() {
        let t = "/callback?code=AQ%2Bx_y&state=s1";
        assert_eq!(query_param(t, "code").as_deref(), Some("AQ+x_y"));
        assert_eq!(query_param(t, "state").as_deref(), Some("s1"));
        assert_eq!(query_param(t, "error"), None);
        assert_eq!(query_param("/callback", "code"), None);
        assert_eq!(decode("%zz%4"), "%zz%4");
    }
}
