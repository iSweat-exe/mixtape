//! Pairing a phone with a computer: the computer shows a link (as a QR code), the phone opens a
//! direct encrypted connection to it, and receives one payload.
//!
//! - The link carries the computer's address and a secret of 32 random bytes. QUIC proves the
//!   phone reaches the holder of that address; the secret proves the phone saw the link.
//! - The secret is good for one request, for five minutes.
//! - Nothing is sent before the person accepts on the computer, having compared the short
//!   code both sides show: a link seen by someone else gets nowhere.
//!
//! The connection has its own endpoint and key, apart from the node that shares playlists.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use data_encoding::BASE64URL_NOPAD;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr, PublicKey, SecretKey};
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;
use tokio::sync::oneshot;

use crate::config::{DnsChoice, NetworkConfig};
use crate::network::config::NetworkConfigExt;
use crate::{Error, Result};

const ALPN: &[u8] = b"mixtape/pair/1";
/// Start of a pairing link.
pub const SCHEME: &str = "mixtape://pair/";
const VERSION: u8 = 1;
const OFFER_TTL: Duration = Duration::from_secs(5 * 60);
/// Time left to the person to compare the codes and accept.
const ANSWER_TTL: Duration = Duration::from_secs(2 * 60);
const NETWORK_TTL: Duration = Duration::from_secs(20);
/// Time waited for a relay before the link is made with the direct addresses only.
const ONLINE_TTL: Duration = Duration::from_secs(5);
const MAX_HELLO: usize = 4 * 1024;
const MAX_PAYLOAD: usize = 128 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Link {
    v: u8,
    addr: EndpointAddr,
    secret: String,
}

#[derive(Serialize, Deserialize)]
struct Hello {
    secret: String,
}

#[derive(Serialize, Deserialize)]
struct Answer {
    accepted: bool,
    len: usize,
}

fn network(e: impl std::fmt::Display) -> Error {
    Error::Network(e.to_string())
}

/// The six digits both sides show: they depend on the link and on the phone that answers.
fn code_of(
    secret: &str,
    phone: &PublicKey,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(secret.as_bytes());
    hasher.update(phone.as_bytes());
    let mut first = [0u8; 4];
    first.copy_from_slice(&hasher.finalize().as_bytes()[..4]);
    let n = u32::from_be_bytes(first) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Compares without stopping at the first difference.
fn same(
    a: &str,
    b: &str,
) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn encode_link(link: &Link) -> Result<String> {
    let json = serde_json::to_vec(link).map_err(network)?;
    Ok(format!("{SCHEME}{}", BASE64URL_NOPAD.encode(&json)))
}

fn parse_link(text: &str) -> Result<Link> {
    let invalid = || Error::Protocol("this is not a pairing code of Mixtape".into());
    let body = text.trim().strip_prefix(SCHEME).ok_or_else(invalid)?;
    let json = BASE64URL_NOPAD.decode(body.as_bytes()).map_err(|_| invalid())?;
    let link: Link = serde_json::from_slice(&json).map_err(|_| invalid())?;
    if link.v != VERSION {
        return Err(Error::Protocol("update Mixtape on both devices".into()));
    }
    Ok(link)
}

async fn write(
    send: &mut SendStream,
    bytes: &[u8],
) -> Result<()> {
    let len = u32::try_from(bytes.len()).map_err(network)?;
    send.write_all(&len.to_be_bytes()).await.map_err(network)?;
    send.write_all(bytes).await.map_err(network)
}

async fn read(
    recv: &mut RecvStream,
    max: usize,
) -> Result<Vec<u8>> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.map_err(network)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > max {
        return Err(Error::Protocol("message too large".into()));
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await.map_err(network)?;
    Ok(buf)
}

async fn endpoint(config: &NetworkConfig) -> Result<Endpoint> {
    // The link holds the whole address: nothing to publish in a directory.
    let direct = NetworkConfig { dns: DnsChoice::Disabled, ..config.clone() };
    direct
        .builder()?
        .secret_key(SecretKey::generate())
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(network)
}

fn runtime() -> Result<Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("mixtape-pairing")
        .enable_all()
        .build()?)
}

/// Where the computer's offer stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfferStatus {
    /// The code is shown, no phone has answered.
    Waiting,
    /// A phone asks: compare this code with the one it shows.
    Asking {
        code: String,
    },
    Sending,
    Done,
    Refused,
    Expired,
    Failed(String),
}

struct Shared {
    status: OfferStatus,
    answer: Option<oneshot::Sender<bool>>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// The computer's side. Dropping it withdraws the offer.
pub struct Offer {
    link: String,
    shared: Arc<Mutex<Shared>>,
    endpoint: Endpoint,
    runtime: Option<Runtime>,
}

impl std::fmt::Debug for Offer {
    // The link holds a secret.
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("Offer")
    }
}

impl Offer {
    /// Starts waiting for a phone, which will receive `payload`. Blocking.
    pub fn start(
        config: &NetworkConfig,
        payload: Vec<u8>,
    ) -> Result<Self> {
        if payload.len() > MAX_PAYLOAD {
            return Err(Error::Protocol("too much to send".into()));
        }
        let runtime = runtime()?;
        let secret = BASE64URL_NOPAD.encode(&SecretKey::generate().to_bytes());
        let (endpoint, addr) = runtime.block_on(async {
            let endpoint = endpoint(config).await?;
            // Without a relay (switched off, or unreachable), the local network still works.
            let _ = tokio::time::timeout(ONLINE_TTL, endpoint.online()).await;
            let addr = endpoint.addr();
            Ok::<_, Error>((endpoint, addr))
        })?;
        let link = encode_link(&Link { v: VERSION, addr, secret: secret.clone() })?;
        let shared = Arc::new(Mutex::new(Shared { status: OfferStatus::Waiting, answer: None }));
        let serving = shared.clone();
        let listening = endpoint.clone();
        runtime.spawn(async move {
            let end = match tokio::time::timeout(OFFER_TTL, request_of(&listening, &secret)).await {
                Err(_) => OfferStatus::Expired,
                Ok(Err(e)) => OfferStatus::Failed(e.to_string()),
                Ok(Ok(asked)) => serve(&serving, asked, &secret, &payload)
                    .await
                    .unwrap_or_else(|e| OfferStatus::Failed(e.to_string())),
            };
            lock(&serving).status = end;
            listening.close().await;
        });
        Ok(Self { link, shared, endpoint, runtime: Some(runtime) })
    }

    /// What the QR code holds.
    pub fn link(&self) -> &str {
        &self.link
    }

    pub fn status(&self) -> OfferStatus {
        lock(&self.shared).status.clone()
    }

    /// The person's answer to the phone that asks.
    pub fn answer(
        &self,
        accept: bool,
    ) {
        if let Some(answer) = lock(&self.shared).answer.take() {
            // The phone may be gone: the status says so.
            let _ = answer.send(accept);
        }
    }
}

impl Drop for Offer {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            let endpoint = self.endpoint.clone();
            runtime.block_on(async move { endpoint.close().await });
            runtime.shutdown_background();
        }
    }
}

struct Asked {
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
}

/// Waits for a connection that knows the secret; the others are dropped.
async fn request_of(
    endpoint: &Endpoint,
    secret: &str,
) -> Result<Asked> {
    loop {
        let incoming = endpoint.accept().await.ok_or_else(|| network("closed"))?;
        let attempt = async {
            let connection = incoming.await.map_err(network)?;
            let (send, mut recv) = connection.accept_bi().await.map_err(network)?;
            let hello: Hello =
                serde_json::from_slice(&read(&mut recv, MAX_HELLO).await?).map_err(network)?;
            if !same(&hello.secret, secret) {
                connection.close(1u32.into(), b"unknown code");
                return Err(Error::Protocol("unknown code".into()));
            }
            Ok(Asked { connection, send, recv })
        };
        if let Ok(Ok(asked)) = tokio::time::timeout(NETWORK_TTL, attempt).await {
            return Ok(asked);
        }
    }
}

async fn serve(
    shared: &Mutex<Shared>,
    asked: Asked,
    secret: &str,
    payload: &[u8],
) -> Result<OfferStatus> {
    let Asked { connection, mut send, mut recv } = asked;
    let (answer, decided) = oneshot::channel();
    {
        let mut shared = lock(shared);
        shared.status = OfferStatus::Asking { code: code_of(secret, &connection.remote_id()) };
        shared.answer = Some(answer);
    }
    let accepted = matches!(tokio::time::timeout(ANSWER_TTL, decided).await, Ok(Ok(true)));
    let answer = Answer { accepted, len: if accepted { payload.len() } else { 0 } };
    write(&mut send, &serde_json::to_vec(&answer).map_err(network)?).await?;
    if accepted {
        lock(shared).status = OfferStatus::Sending;
        send.write_all(payload).await.map_err(network)?;
    }
    send.finish().map_err(network)?;
    // The phone says it has everything; closing before would cut the transfer.
    let mut done = [0u8; 1];
    let acknowledged = recv.read_exact(&mut done).await.is_ok();
    connection.close(0u32.into(), b"done");
    Ok(match (accepted, acknowledged) {
        (false, _) => OfferStatus::Refused,
        (true, true) => OfferStatus::Done,
        (true, false) => OfferStatus::Failed("the phone did not receive everything".into()),
    })
}

/// The phone's side: asks the computer of `link` for its payload. `show_code` receives the
/// code the person compares. Blocking.
pub fn receive(
    config: &NetworkConfig,
    link: &str,
    show_code: impl FnOnce(String),
) -> Result<Vec<u8>> {
    let link = parse_link(link)?;
    let runtime = runtime()?;
    runtime.block_on(async {
        let endpoint = endpoint(config).await?;
        let result = fetch(&endpoint, link, show_code).await;
        endpoint.close().await;
        result
    })
}

async fn fetch(
    endpoint: &Endpoint,
    link: Link,
    show_code: impl FnOnce(String),
) -> Result<Vec<u8>> {
    let unreachable = "the computer cannot be reached: show a new code on it";
    let connection = tokio::time::timeout(NETWORK_TTL, endpoint.connect(link.addr, ALPN))
        .await
        .map_err(|_| network(unreachable))?
        .map_err(|_| network(unreachable))?;
    let (mut send, mut recv) = connection.open_bi().await.map_err(network)?;
    let hello = Hello { secret: link.secret.clone() };
    write(&mut send, &serde_json::to_vec(&hello).map_err(network)?).await?;
    show_code(code_of(&link.secret, &endpoint.id()));
    let header = tokio::time::timeout(ANSWER_TTL + NETWORK_TTL, read(&mut recv, MAX_HELLO))
        .await
        .map_err(|_| network("the computer did not answer"))?
        .map_err(|_| network("this code was already used or has expired"))?;
    let answer: Answer = serde_json::from_slice(&header).map_err(network)?;
    let payload = if answer.accepted && answer.len <= MAX_PAYLOAD {
        let mut payload = vec![0u8; answer.len];
        recv.read_exact(&mut payload).await.map_err(network)?;
        Some(payload)
    } else {
        None
    };
    send.write_all(&[1]).await.map_err(network)?;
    send.finish().map_err(network)?;
    // Lets the computer read the acknowledgement before the connection goes.
    let _ = tokio::time::timeout(NETWORK_TTL, connection.closed()).await;
    payload.ok_or_else(|| network("the computer refused"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::thread;
    use std::time::Instant;

    use super::*;
    use crate::config::RelayChoice;

    fn local() -> NetworkConfig {
        NetworkConfig {
            relay: RelayChoice::Disabled,
            dns: DnsChoice::Disabled,
            bind: Some("127.0.0.1:0".parse().unwrap()),
        }
    }

    fn wait(
        offer: &Offer,
        wanted: impl Fn(&OfferStatus) -> bool,
    ) -> OfferStatus {
        let start = Instant::now();
        loop {
            let status = offer.status();
            if wanted(&status) || start.elapsed() > Duration::from_secs(30) {
                return status;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn pair(accept: bool) -> (Result<Vec<u8>>, OfferStatus, String, String) {
        let offer = Offer::start(&local(), b"profile".to_vec()).unwrap();
        let link = offer.link().to_owned();
        let (shown, code) = std::sync::mpsc::channel();
        let phone =
            thread::spawn(move || receive(&local(), &link, |code| shown.send(code).unwrap()));
        let asking = wait(&offer, |s| matches!(s, OfferStatus::Asking { .. }));
        let OfferStatus::Asking { code: on_computer } = asking else {
            panic!("no request: {asking:?}");
        };
        offer.answer(accept);
        let received = phone.join().unwrap();
        let end = wait(&offer, |s| !matches!(s, OfferStatus::Asking { .. } | OfferStatus::Sending));
        (received, end, on_computer, code.recv().unwrap())
    }

    #[test]
    fn an_accepted_phone_receives_the_payload() {
        let (received, end, on_computer, on_phone) = pair(true);
        assert_eq!(received.unwrap(), b"profile");
        assert_eq!(end, OfferStatus::Done);
        assert_eq!(on_computer, on_phone);
    }

    #[test]
    fn a_refused_phone_receives_nothing() {
        let (received, end, ..) = pair(false);
        assert!(received.is_err());
        assert_eq!(end, OfferStatus::Refused);
    }

    #[test]
    fn a_wrong_secret_does_not_reach_the_person() {
        let offer = Offer::start(&local(), b"profile".to_vec()).unwrap();
        let mut link = parse_link(offer.link()).unwrap();
        link.secret = "guess".into();
        let forged = encode_link(&link).unwrap();
        assert!(receive(&local(), &forged, |_| {}).is_err());
        assert_eq!(offer.status(), OfferStatus::Waiting);
    }

    #[test]
    fn other_links_are_refused() {
        assert!(parse_link("mixtape://join/abc").is_err());
        assert!(parse_link("mixtape://pair/!!!").is_err());
    }
}
