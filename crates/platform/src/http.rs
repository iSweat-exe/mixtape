use std::time::Duration;

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

impl Method {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }
}

/// Une requête HTTP, indépendante du client qui l'enverra.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// Délai global. Le navigateur peut l'ignorer.
    pub timeout: Option<Duration>,
}

impl Request {
    fn new(
        method: Method,
        url: impl Into<String>,
    ) -> Self {
        Self {
            method,
            url: url.into(),
            query: Vec::new(),
            headers: Vec::new(),
            body: None,
            timeout: None,
        }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self::new(Method::Get, url)
    }

    pub fn post(url: impl Into<String>) -> Self {
        Self::new(Method::Post, url)
    }

    pub fn query(
        mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.query.push((key.into(), value.into()));
        self
    }

    /// Un navigateur refuse certains en-têtes (`User-Agent`, `Cookie`…) et les ignore.
    pub fn header(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(
        mut self,
        body: impl Into<Vec<u8>>,
    ) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn timeout(
        mut self,
        timeout: Duration,
    ) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// L'adresse complète, paramètres encodés : la même pour tous les clients.
    pub fn full_url(&self) -> String {
        if self.query.is_empty() {
            return self.url.clone();
        }
        let sep = if self.url.contains('?') { '&' } else { '?' };
        let params: Vec<String> = self
            .query
            .iter()
            .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
            .collect();
        format!("{}{sep}{}", self.url, params.join("&"))
    }
}

/// Une réponse reçue en entier. Un statut d'erreur (404, 429…) est une réponse,
/// pas une panne : chaque service l'interprète lui-même.
#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// En-tête par son nom, sans tenir compte de la casse.
    pub fn header(
        &self,
        name: &str,
    ) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Corps lu comme du texte UTF-8 (les octets invalides sont remplacés).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Client HTTP. Asynchrone partout : le navigateur ne sait pas bloquer.
///
/// Sur le bureau, la réalisation actuelle (`ureq`) bloque le fil appelant jusqu'à la
/// réponse, comme le code existant : à appeler depuis un fil d'arrière-plan. Les
/// futures ne sont `Send` que hors navigateur.
#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
pub trait Http: Send + Sync {
    async fn send(
        &self,
        request: Request,
    ) -> Result<Response>;
}

/// Encodage pour les paramètres d'une URL (RFC 3986 : seuls les caractères
/// non réservés restent tels quels).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_is_encoded_and_appended() {
        let r = Request::get("https://x.test/get").query("a", "é &").query("b", "2");
        assert_eq!(r.full_url(), "https://x.test/get?a=%C3%A9%20%26&b=2");
        let r = Request::get("https://x.test/get?z=1").query("b", "2");
        assert_eq!(r.full_url(), "https://x.test/get?z=1&b=2");
        assert_eq!(Request::get("https://x.test/").full_url(), "https://x.test/");
    }

    #[test]
    fn response_helpers() {
        let r = Response {
            status: 200,
            headers: vec![("Retry-After".into(), "3".into())],
            body: "été".as_bytes().to_vec(),
        };
        assert_eq!(r.header("retry-after"), Some("3"));
        assert_eq!(r.text(), "été");
        assert!(r.is_success());
    }
}
