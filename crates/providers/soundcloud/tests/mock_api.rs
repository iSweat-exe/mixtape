//! Parcours complets contre un faux serveur SoundCloud local : jeton, recherche,
//! flux (v2 et officiel avec redirection), erreurs d'authentification.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use mixtape_provider::{AudioSource, Error};
use mixtape_soundcloud::{Credentials, Endpoints, SoundCloud};

const TRACK: &str = r#"{"id":42,"title":"Lumière de verre","duration":224000,
  "artwork_url":"https://i1.sndcdn.com/artworks-x-large.jpg","user":{"username":"quais"},
  "track_authorization":"auth-1","policy":"ALLOW",
  "media":{"transcodings":[{"url":"BASE/media/42/stream/hls","preset":"mp3_1_0","snipped":false,
  "format":{"protocol":"hls","mime_type":"audio/mpeg"}}]}}"#;

/// Piste dont la première version (HLS MP3) a été retirée par SoundCloud.
const TRACK_43: &str = r#"{"id":43,"title":"Ressac","duration":201000,"user":{"username":"neon"},
  "track_authorization":"auth-2","policy":"ALLOW",
  "media":{"transcodings":[
    {"url":"BASE/media/43/aac","preset":"aac_160k","snipped":false,"format":{"protocol":"hls","mime_type":"audio/mp4; codecs=\"mp4a.40.2\""}},
    {"url":"BASE/media/43/gone","preset":"mp3_1_0","snipped":false,"format":{"protocol":"hls","mime_type":"audio/mpeg"}}]}}"#;

/// Requêtes reçues : (ligne de requête, requête entière en minuscules).
type Seen = Arc<Mutex<Vec<(String, String)>>>;

/// Serveur qui répond `n` requêtes selon le chemin.
fn serve(n: usize) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let log = Arc::clone(&seen);
    let b = base.clone();
    std::thread::spawn(move || {
        for _ in 0..n {
            let Ok((mut conn, _)) = listener.accept() else {
                return;
            };
            let req = read_request(&mut conn);
            let line = req.lines().next().unwrap_or("").to_owned();
            log.lock().unwrap().push((line.clone(), req.to_lowercase()));
            let path = line.split_whitespace().nth(1).unwrap_or("").to_owned();
            let (status, extra, body): (&str, String, String) = if path.starts_with("/oauth/token")
            {
                (
                    "200 OK",
                    String::new(),
                    r#"{"access_token":"tok-9","expires_in":3600}"#.into(),
                )
            } else if path.starts_with("/search/tracks") || path.starts_with("/tracks?") {
                if path.contains("client_id=bad") {
                    ("401 Unauthorized", String::new(), "{}".into())
                } else {
                    (
                        "200 OK",
                        String::new(),
                        format!(r#"{{"collection":[{}]}}"#, TRACK.replace("BASE", &b)),
                    )
                }
            } else if path.starts_with("/tracks/43") {
                ("200 OK", String::new(), TRACK_43.replace("BASE", &b))
            } else if path.starts_with("/media/43/gone") {
                ("404 Not Found", String::new(), "{}".into())
            } else if path.starts_with("/media/43/aac") {
                (
                    "200 OK",
                    String::new(),
                    format!(r#"{{"url":"{b}/cdn/43/aac.m3u8"}}"#),
                )
            } else if path.starts_with("/media/42/stream/hls") {
                (
                    "200 OK",
                    String::new(),
                    format!(r#"{{"url":"{b}/cdn/42/playlist.m3u8"}}"#),
                )
            } else if path.starts_with("/tracks/42/streams") {
                (
                    "200 OK",
                    String::new(),
                    format!(r#"{{"http_mp3_128_url":"{b}/tracks/42/stream"}}"#),
                )
            } else if path.starts_with("/tracks/42/stream") {
                (
                    "302 Found",
                    format!("Location: {b}/cdn/42.mp3\r\n"),
                    String::new(),
                )
            } else {
                ("404 Not Found", String::new(), "{}".into())
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = conn.write_all(head.as_bytes());
            let _ = conn.write_all(body.as_bytes());
        }
    });
    (base, seen)
}

/// Lit une requête entière : en-têtes, puis le corps annoncé par Content-Length
/// (sinon la réponse part pendant que le client écrit encore son POST).
fn read_request(conn: &mut std::net::TcpStream) -> String {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = conn.read(&mut buf).unwrap_or(0);
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&data);
        if let Some(end) = text.find("\r\n\r\n") {
            let body_len = text[..end]
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            if data.len() >= end + 4 + body_len {
                break;
            }
        }
    }
    String::from_utf8_lossy(&data).into_owned()
}

fn endpoints(base: &str) -> Endpoints {
    Endpoints {
        v2: base.into(),
        official: base.into(),
        token: format!("{base}/oauth/token"),
    }
}

#[test]
fn web_client_id_search_and_hls_stream() {
    let (base, seen) = serve(2);
    let sc = SoundCloud::with_endpoints(
        Some(Credentials::WebClientId("cid-123".into())),
        endpoints(&base),
    );
    let tracks = sc.search_tracks("lumière", 10).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].title, "Lumière de verre");

    // La piste est en mémoire : le flux se demande sans refaire de recherche.
    match sc.stream(42).unwrap() {
        AudioSource::Hls { url, container, .. } => {
            assert_eq!(url, format!("{base}/cdn/42/playlist.m3u8"));
            assert_eq!(container.as_deref(), Some("mp3"));
        }
        other => panic!("HLS attendu, reçu {other:?}"),
    }
    let log = seen.lock().unwrap();
    assert!(log[0].0.contains("q=lumi%C3%A8re") && log[0].0.contains("client_id=cid-123"));
    assert!(log[1].0.contains("track_authorization=auth-1"));
}

#[test]
fn official_api_uses_token_and_hides_it_from_cdn() {
    let (base, seen) = serve(4);
    let creds = Credentials::Official {
        client_id: "app".into(),
        client_secret: "s3cret".into(),
    };
    let sc = SoundCloud::with_endpoints(Some(creds), endpoints(&base));
    assert_eq!(sc.search_tracks("ressac", 5).unwrap().len(), 1);
    match sc.stream(42).unwrap() {
        AudioSource::Http { url, headers } => {
            assert_eq!(url, format!("{base}/cdn/42.mp3"), "redirection suivie");
            assert!(headers.is_empty(), "le jeton n'est pas transmis au CDN");
        }
        other => panic!("HTTP attendu, reçu {other:?}"),
    }
    let log = seen.lock().unwrap();
    // Jeton demandé une seule fois, en Basic (« app:s3cret »), puis utilisé en OAuth.
    assert!(log[0].0.starts_with("POST /oauth/token"));
    assert!(
        log[0].1.contains("authorization: basic yxbwonmzy3jlda=="),
        "{}",
        log[0].1
    );
    assert!(log[1].1.contains("authorization: oauth tok-9"));
    assert_eq!(
        log.iter()
            .filter(|(l, _)| l.contains("/oauth/token"))
            .count(),
        1
    );
}

#[test]
fn errors_are_reported() {
    let sc = SoundCloud::new(None);
    assert!(matches!(
        sc.search_tracks("x", 1),
        Err(Error::NotAuthenticated)
    ));

    let (base, _) = serve(1);
    let sc = SoundCloud::with_endpoints(
        Some(Credentials::WebClientId("bad".into())),
        endpoints(&base),
    );
    assert!(matches!(
        sc.search_tracks("x", 1),
        Err(Error::NotAuthenticated)
    ));
}

#[test]
fn falls_back_when_a_stream_version_is_gone() {
    let (base, seen) = serve(3);
    let sc = SoundCloud::with_endpoints(
        Some(Credentials::WebClientId("cid".into())),
        endpoints(&base),
    );
    match sc.stream(43).unwrap() {
        AudioSource::Hls { url, container, .. } => {
            assert_eq!(
                url,
                format!("{base}/cdn/43/aac.m3u8"),
                "deuxième version utilisée"
            );
            assert_eq!(container.as_deref(), Some("m4a"));
        }
        other => panic!("HLS attendu, reçu {other:?}"),
    }
    let log = seen.lock().unwrap();
    assert!(log[1].0.contains("/media/43/gone"), "MP3 essayé en premier");
    assert!(log[2].0.contains("/media/43/aac"));
}
