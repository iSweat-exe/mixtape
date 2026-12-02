//! Requêtes HTTP des sources de paroles : client identifié (LRCLIB et Unison
//! demandent d'indiquer l'application), et nouvel essai poli quand le serveur
//! est occupé (429, 503).

use std::time::Duration;

/// Identification demandée par les deux services : nom, version, adresse du projet.
pub const USER_AGENT: &str = concat!(
    "Mixtape/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/iSweat-exe/mixtape)"
);

/// Nombre d'essais en tout quand le serveur répond 429 ou 503.
const ATTEMPTS: usize = 3;
/// Attente maximale entre deux essais, même si le serveur en demande plus.
const MAX_WAIT: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// GET avec paramètres. Bloquant. Les statuts d'erreur sont rendus comme réponses ;
/// seules les pannes réseau sont des `Err`.
pub fn get(url: &str, query: &[(&str, String)]) -> Result<Reply, String> {
    let agent = agent();
    let mut last = None;
    for attempt in 0..ATTEMPTS {
        let mut request = agent.get(url).header("User-Agent", USER_AGENT);
        for (key, value) in query {
            request = request.query(*key, value.as_str());
        }
        let mut response = request.call().map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let reply = Reply { status, body };
        if !matches!(status, 429 | 503) || attempt + 1 == ATTEMPTS {
            return Ok(reply);
        }
        last = Some(reply);
        let wait = retry_after.map_or(Duration::from_secs(1), Duration::from_secs);
        std::thread::sleep(wait.min(MAX_WAIT));
    }
    last.ok_or_else(|| "aucune réponse".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::testutil::serve;

    #[test]
    fn identifies_the_app_and_passes_the_query() {
        let (base, server) = serve(vec![(200, String::from("{}"))]);
        let reply = get(
            &format!("{base}/x"),
            &[("a", "é &".into()), ("b", "2".into())],
        )
        .unwrap();
        assert_eq!(reply.status, 200);
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("GET /x?a=%C3%A9%20%26&b=2 "), "{}", requests[0]);
        assert!(USER_AGENT.starts_with("Mixtape/"));
    }

    #[test]
    fn retries_a_busy_server_once_it_recovers() {
        let (base, server) = serve(vec![(503, "busy".into()), (200, "ok".into())]);
        let reply = get(&format!("{base}/x"), &[]).unwrap();
        assert_eq!((reply.status, reply.body.as_str()), (200, "ok"));
        assert_eq!(server.join().unwrap().len(), 2);
    }

    #[test]
    fn gives_up_after_a_few_attempts() {
        let (base, server) = serve(vec![
            (429, "a".into()),
            (429, "b".into()),
            (429, "c".into()),
        ]);
        let reply = get(&format!("{base}/x"), &[]).unwrap();
        assert_eq!(reply.status, 429);
        assert_eq!(server.join().unwrap().len(), ATTEMPTS);
    }
}
