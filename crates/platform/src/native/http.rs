use std::time::Duration;

use crate::http::{Http, Method, Request, Response};
use crate::{Error, Result};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// HTTP du bureau, avec `ureq`. **Bloque le fil appelant** jusqu'à la réponse
/// (la future rendue est déjà prête) : à appeler depuis un fil d'arrière-plan.
#[derive(Debug, Default, Clone, Copy)]
pub struct UreqHttp;

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        // Un 404 ou un 429 est une réponse que l'appelant interprète.
        .http_status_as_error(false)
        .build()
        .into()
}

fn net(e: impl std::fmt::Display) -> Error {
    Error::Network(e.to_string())
}

#[async_trait::async_trait]
impl Http for UreqHttp {
    async fn send(
        &self,
        request: Request,
    ) -> Result<Response> {
        let agent = agent(request.timeout.unwrap_or(DEFAULT_TIMEOUT));
        let url = request.full_url();
        let mut response = match request.method {
            Method::Get => {
                let mut r = agent.get(&url);
                for (k, v) in &request.headers {
                    r = r.header(k, v);
                }
                r.call()
            }
            Method::Post => {
                let mut r = agent.post(&url);
                for (k, v) in &request.headers {
                    r = r.header(k, v);
                }
                r.send(request.body.as_deref().unwrap_or_default())
            }
        }
        .map_err(net)?;

        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_owned(), v.to_str().ok()?.to_owned())))
            .collect();
        let body = response.body_mut().read_to_vec().map_err(net)?;
        Ok(Response { status, headers, body })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    /// Serveur d'une seule réponse ; renvoie l'adresse et la requête reçue.
    fn serve_once(
        status: &'static str,
        body: &'static str,
    ) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nRetry-After: 2\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (base, handle)
    }

    #[test]
    fn get_passes_query_and_headers_and_keeps_error_statuses() {
        let (base, server) = serve_once("429 Too Many Requests", "calme");
        let request = Request::get(format!("{base}/x"))
            .query("a", "é &")
            .header("User-Agent", "Mixtape/test");
        let reply = futures::executor::block_on(UreqHttp.send(request)).unwrap();

        assert_eq!(reply.status, 429);
        assert!(!reply.is_success());
        assert_eq!(reply.text(), "calme");
        assert_eq!(reply.header("retry-after"), Some("2"));
        let sent = server.join().unwrap();
        assert!(sent.starts_with("GET /x?a=%C3%A9%20%26 "), "{sent}");
        assert!(sent.to_lowercase().contains("user-agent: mixtape/test"), "{sent}");
    }

    #[test]
    fn network_failure_is_an_error() {
        // Port fermé : rien n'écoute.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let result =
            futures::executor::block_on(UreqHttp.send(Request::get(format!("http://{addr}/"))));
        assert!(matches!(result, Err(Error::Network(_))));
    }
}
