//! Appels HTTP à l'API web interne (« InnerTube ») de YouTube Music (bloquants).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_provider::{Error, Result};
use serde_json::{Value, json};

/// Adresses (modifiables pour les tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    /// `https://music.youtube.com` : recherche, pages, bibliothèque.
    pub music: String,
    /// `https://www.youtube.com` : description des flux (`player`).
    pub player: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            music: "https://music.youtube.com".into(),
            player: "https://www.youtube.com".into(),
        }
    }
}

/// Client « web » de YouTube Music, celui du site.
const WEB_REMIX_VERSION: &str = "1.20250219.01.00";
const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const ORIGIN: &str = "https://music.youtube.com";

/// Filtres de recherche (paramètre `params` du site).
pub const FILTER_SONGS: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";
/// Filtre « Artistes » de la recherche.
pub const FILTER_ARTISTS: &str = "EgWKAQIgAWoMEA4QChADEAQQCRAF";

/// Session Google : cookies du navigateur de connexion.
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

impl Cookies {
    fn get(
        &self,
        name: &str,
    ) -> Option<&str> {
        self.0.split(';').find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == name).then_some(v)
        })
    }

    /// Vrai si les cookies permettent d'appeler l'API au nom du compte.
    pub fn is_valid(&self) -> bool {
        self.sapisid().is_some()
    }

    fn sapisid(&self) -> Option<&str> {
        self.get("__Secure-3PAPISID").or_else(|| self.get("SAPISID"))
    }

    /// En-tête `Authorization` attendu par le site : `SAPISIDHASH ts_sha1(ts sapisid origin)`.
    pub fn authorization(
        &self,
        now_secs: u64,
    ) -> Option<String> {
        let sapisid = self.sapisid()?;
        let digest = sha1_smol::Sha1::from(format!("{now_secs} {sapisid} {ORIGIN}"))
            .digest()
            .to_string();
        Some(format!("SAPISIDHASH {now_secs}_{digest}"))
    }
}

pub fn agent() -> ureq::Agent {
    mixtape_provider::http_agent(Duration::from_secs(20))
}

fn map_status(status: u16) -> Error {
    match status {
        401 | 403 => Error::NotAuthenticated,
        404 => Error::NotFound("YouTube Music".into()),
        429 => Error::Network("YouTube limite les requêtes, réessayez dans un moment".into()),
        s => Error::Network(format!("YouTube Music a répondu {s}")),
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
        .map_err(|e| Error::Other(format!("réponse YouTube Music illisible : {e}")))
}

/// Appel au client web de music.youtube.com.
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
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        headers.push(("Cookie", c.0.clone()));
        headers.push(("X-Goog-AuthUser", "0".to_owned()));
        headers.push(("X-Origin", ORIGIN.to_owned()));
        if let Some(a) = c.authorization(now) {
            headers.push(("Authorization", a));
        }
    }
    let url = format!("{}/youtubei/v1/{method}?prettyPrint=false", endpoints.music);
    post_json(&url, &headers, &body)
}

/// `visitorData` renvoyé par le service, à réutiliser dans les appels suivants.
pub fn visitor_data(response: &Value) -> Option<String> {
    response
        .pointer("/responseContext/visitorData")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Le service dit-il que la requête vient d'un compte connecté ?
/// (`responseContext.serviceTrackingParams[].params[]` : `logged_in` = `"1"` ou `"0"`).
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
        let a = c.authorization(1700000000).unwrap();
        let expected = sha1_smol::Sha1::from("1700000000 abc https://music.youtube.com")
            .digest()
            .to_string();
        assert_eq!(a, format!("SAPISIDHASH 1700000000_{expected}"));
        assert!(!Cookies("PREF=x".into()).is_valid());
    }
}
