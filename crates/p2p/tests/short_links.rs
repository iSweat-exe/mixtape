//! Short links, against a directory on this machine.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "a test stops at the first surprise")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mixtape_p2p::invite::SCHEME;
use mixtape_p2p::listen::LISTEN_SCHEME;
use mixtape_p2p::{GuestRights, Identity, NetworkConfig, Node, Role};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const HOUR: Duration = Duration::from_secs(3600);

type Records = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// Answers one request: `PUT` keeps the body under its path, `GET` gives it back.
async fn answer(
    mut stream: TcpStream,
    records: Records,
) -> Option<()> {
    let mut request = Vec::new();
    let head = loop {
        if stream.read_buf(&mut request).await.ok()? == 0 {
            return None;
        }
        if let Some(at) = request.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
    };
    let text = String::from_utf8_lossy(&request[..head]).to_lowercase();
    let mut words = text.split_whitespace();
    let (method, path) = (words.next()?.to_owned(), words.next()?.to_owned());
    let (status, body) = if method == "put" {
        let length = text.split("content-length:").nth(1)?.split_whitespace().next()?;
        let end = head + length.parse::<usize>().ok()?;
        while request.len() < end {
            stream.read_buf(&mut request).await.ok()?;
        }
        records.lock().unwrap().insert(path, request[head..end].to_vec());
        ("204 No Content", Vec::new())
    } else {
        match records.lock().unwrap().get(&path) {
            Some(record) => ("200 OK", record.clone()),
            None => ("404 Not Found", Vec::new()),
        }
    };
    let length = body.len();
    let head =
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).await.ok()?;
    stream.write_all(&body).await.ok()
}

async fn directory() -> (url::Url, Records) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let url = format!("http://{}/pkarr", listener.local_addr().unwrap()).parse().unwrap();
    let records = Records::default();
    let kept = records.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(answer(stream, kept.clone()));
        }
    });
    (url, records)
}

async fn node(name: &str) -> Node {
    Node::spawn(Identity::generate(), Some(name.into()), NetworkConfig::local_only(), None)
        .await
        .expect("node startup")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_code_joins_a_playlist() {
    let (url, records) = directory().await;
    let (sacha, ines) = (node("Sacha").await, node("Ines").await);
    sacha.use_directory(Some(url.clone()));
    ines.use_directory(Some(url));
    let id = sacha.create_playlist("Evening drive").unwrap();
    let full = sacha.invite(&id, Role::Editor, HOUR, true).unwrap();
    let short = sacha.shorten(SCHEME, full.clone(), HOUR).await;
    assert_eq!(short.len(), SCHEME.len() + 16, "{short}");

    // The directory learns neither the code nor what it opens.
    {
        let records = records.lock().unwrap();
        assert_eq!(records.len(), 1);
        let (path, record) = records.iter().next().unwrap();
        let seen = format!("{path} {}", String::from_utf8_lossy(record));
        assert!(!seen.contains(&short[SCHEME.len()..]));
        assert!(!seen.contains(&full[SCHEME.len()..][..40]));
    }

    assert_eq!(ines.join(&format!(" {short}\n")).await.unwrap(), id);
    // The document follows the welcome.
    for _ in 0..200 {
        if ines.playlist(&id).is_some_and(|p| p.title == "Evening drive") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(ines.playlist(&id).unwrap().title, "Evening drive");

    let unknown = ines.join("mixtape://join/0000000000000000").await.unwrap_err().to_string();
    assert!(unknown.contains("unknown or has expired"), "{unknown}");
    // A code opens what it was made for, nothing else.
    let code = &short[SCHEME.len()..];
    assert!(ines.join_listening_link(&format!("{LISTEN_SCHEME}{code}")).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_code_joins_a_listening_session() {
    let (url, _) = directory().await;
    let (sacha, ines) = (node("Sacha").await, node("Ines").await);
    sacha.use_directory(Some(url.clone()));
    ines.use_directory(Some(url));
    sacha.start_listening("Evening", None, GuestRights::ALL).await.unwrap();
    let full = sacha.listen_link(HOUR).unwrap();
    let short = sacha.shorten(LISTEN_SCHEME, full, HOUR).await;
    assert_eq!(short.len(), LISTEN_SCHEME.len() + 16, "{short}");
    ines.join_listening_link(&short).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn without_a_directory_the_full_link_is_given() {
    let (sacha, ines) = (node("Sacha").await, node("Ines").await);
    let id = sacha.create_playlist("Evening drive").unwrap();
    let full = sacha.invite(&id, Role::Editor, HOUR, false).unwrap();
    assert_eq!(sacha.shorten(SCHEME, full.clone(), HOUR).await, full, "turned off");
    let nobody = TcpListener::bind(("127.0.0.1", 0)).await.unwrap().local_addr().unwrap();
    sacha.use_directory(Some(format!("http://{nobody}/pkarr").parse().unwrap()));
    assert_eq!(sacha.shorten(SCHEME, full.clone(), HOUR).await, full, "does not answer");
    assert_eq!(ines.join(&full).await.unwrap(), id);
}

/// The public directory keeps and gives back a real invitation, with the longest texts.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "uses dns.iroh.link"]
async fn the_public_directory_keeps_short_links() {
    let public: url::Url = "https://dns.iroh.link/pkarr".parse().unwrap();
    let (sacha, ines) = (node("Sacha").await, node("Ines").await);
    sacha.use_directory(Some(public.clone()));
    ines.use_directory(Some(public));
    let id = sacha.create_playlist(&"A long title ".repeat(8)).unwrap();
    let full = sacha.invite(&id, Role::Editor, HOUR, true).unwrap();
    let short = sacha.shorten(SCHEME, full, HOUR).await;
    assert_eq!(short.len(), SCHEME.len() + 16, "{short}");
    assert_eq!(ines.join(&short).await.unwrap(), id);
}
