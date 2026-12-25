//! The devices of one person keep their likes, history, positions and settings alike.
//!
//! Protocol `mixtape/self/1`, one connection per exchange, made of frames `length (u32) +
//! JSON`:
//!
//! 1. The client sends `Hello`: its device certificate and its address.
//! 2. The host checks that the QUIC key of the client is the certified device, and that the
//!    certificate was signed by **its own** user key: only a device paired with this one has
//!    it. It answers with its own `Hello`, which the client checks in the same way, and the
//!    digests of what it holds.
//! 3. The client says what it has in the groups that differ; each side then sends what the
//!    other lacks (see [`crate::personal`]). When nothing differs, the exchange ends there.
//!
//! Nothing of the person leaves before the other side has been checked.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use iroh::endpoint::{Connection, ConnectionError, RecvStream, SendStream};
use iroh::{EndpointAddr, PublicKey};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::node::{Inner, JournalKind, Node};
use crate::keys::DeviceCert;
use crate::personal::{Have, Items, Ledger, Personal};
use crate::store::OwnDevice;
use crate::{Error, Result, now_ms};

pub(super) const ALPN: &[u8] = b"mixtape/self/1";
const MAX_FRAME: usize = 16 * 1024 * 1024;
/// The first message is read before knowing who sends it.
const MAX_HELLO: usize = 64 * 1024;
/// Closes a connection from a device of someone else.
const NOT_MINE: u32 = 1;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A first exchange carries a whole history, over a relay in the worst case.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(120);
/// Items per frame: a long history is sent in several.
const ITEMS_PER_FRAME: usize = 2_000;
/// Devices kept; the one not seen for the longest time is forgotten beyond this many.
const MAX_DEVICES: usize = 16;
/// Wait before a device that did not answer is tried again; doubled each time.
const FIRST_WAIT_MS: u64 = 60_000;
const LONGEST_WAIT_MS: u64 = 15 * 60_000;

#[derive(Debug, Serialize, Deserialize)]
struct Hello {
    cert: DeviceCert,
    addr: EndpointAddr,
    /// Its operating system, to recognize it in a list.
    system: String,
    /// From the host only.
    #[serde(default)]
    digests: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Known {
    buckets: Vec<u8>,
    have: Have,
}

#[derive(Debug, Serialize, Deserialize)]
struct Batch {
    items: Items,
    more: bool,
}

/// Another device of the same person, for the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnDeviceStatus {
    pub device: PublicKey,
    /// `windows`, `android`…; empty before the first exchange.
    pub system: String,
    /// Last complete exchange, in milliseconds since the Unix epoch.
    pub synced_at_ms: Option<u64>,
}

#[derive(Default)]
pub(super) struct Own {
    /// The application's data. Without it, no exchange is made or accepted.
    data: OnceLock<Arc<dyn Personal>>,
    devices: Mutex<Vec<OwnDevice>>,
    /// Failures in a row and time of the last one, by device.
    failures: Mutex<HashMap<PublicKey, (u32, u64)>>,
}

impl Own {
    pub(super) fn new(devices: Vec<OwnDevice>) -> Self {
        Self { devices: Mutex::new(devices), ..Self::default() }
    }

    fn devices(&self) -> MutexGuard<'_, Vec<OwnDevice>> {
        self.devices.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn failures(&self) -> MutexGuard<'_, HashMap<PublicKey, (u32, u64)>> {
        self.failures.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn resting(
        &self,
        device: &PublicKey,
        now: u64,
    ) -> bool {
        self.failures().get(device).is_some_and(|(times, at)| {
            let wait = FIRST_WAIT_MS.saturating_mul(1 << (times.saturating_sub(1)).min(10));
            now.saturating_sub(*at) < wait.min(LONGEST_WAIT_MS)
        })
    }
}

fn network(e: impl std::fmt::Display) -> Error {
    Error::Network(e.to_string())
}

async fn write<T: Serialize>(
    send: &mut SendStream,
    message: &T,
) -> Result<()> {
    let bytes = serde_json::to_vec(message)?;
    if bytes.len() > MAX_FRAME {
        return Err(Error::Protocol("frame too large".into()));
    }
    send.write_all(&(bytes.len() as u32).to_be_bytes()).await.map_err(network)?;
    send.write_all(&bytes).await.map_err(network)
}

async fn read<T: DeserializeOwned>(
    recv: &mut RecvStream,
    max: usize,
) -> Result<T> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.map_err(network)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > max {
        return Err(Error::Protocol("frame too large".into()));
    }
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf).await.map_err(network)?;
    Ok(serde_json::from_slice(&buf)?)
}

async fn write_items(
    send: &mut SendStream,
    items: Items,
) -> Result<()> {
    let mut left = items.into_iter().peekable();
    loop {
        let batch: Items = left.by_ref().take(ITEMS_PER_FRAME).collect();
        let more = left.peek().is_some();
        write(send, &Batch { items: batch, more }).await?;
        if !more {
            return Ok(());
        }
    }
}

async fn read_items(recv: &mut RecvStream) -> Result<Items> {
    let mut all = Items::new();
    loop {
        let batch: Batch = read(recv, MAX_FRAME).await?;
        all.extend(batch.items);
        if !batch.more {
            return Ok(all);
        }
    }
}

/// Reading and writing files does not belong on the network's threads.
async fn ledger_of(data: &Arc<dyn Personal>) -> Result<Ledger> {
    let data = data.clone();
    tokio::task::spawn_blocking(move || data.ledger()).await.map_err(network)
}

async fn take_in(
    data: &Arc<dyn Personal>,
    items: Items,
) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let data = data.clone();
    tokio::task::spawn_blocking(move || data.take_in(items)).await.map_err(network)
}

impl Inner {
    fn own_hello(
        &self,
        digests: Vec<String>,
    ) -> Hello {
        Hello {
            cert: self.identity.cert().clone(),
            addr: self.endpoint.addr(),
            system: std::env::consts::OS.to_owned(),
            digests,
        }
    }

    /// The other side is a device of this very person, and the one QUIC speaks to.
    fn is_mine(
        &self,
        conn: &Connection,
        cert: &DeviceCert,
    ) -> bool {
        cert.device == conn.remote_id()
            && cert.user == self.identity.user()
            && cert.verify().is_ok()
    }

    /// The other devices of this person: those met, and those seen in the shared playlists.
    fn own_addrs(&self) -> Vec<EndpointAddr> {
        let me = self.identity.device();
        let user = self.identity.user();
        let mut found: Vec<EndpointAddr> =
            self.own.devices().iter().map(|d| d.addr.clone()).collect();
        let st = self.lock();
        for entry in st.playlists.values() {
            for (device, _) in entry.pl.devices().into_iter().filter(|(_, u)| *u == user) {
                if !found.iter().any(|a| a.id == device) {
                    let hint = entry.hints.iter().find(|a| a.id == device).cloned();
                    found.push(hint.unwrap_or_else(|| EndpointAddr::new(device)));
                }
            }
        }
        found.retain(|a| a.id != me);
        found
    }

    /// Remembers where a device is, and that everything was just exchanged with it.
    fn met(
        &self,
        hello: Hello,
    ) {
        let device = hello.cert.device;
        // An address is taken from its owner only.
        let addr = if hello.addr.id == device { hello.addr } else { EndpointAddr::new(device) };
        self.remember_addr(addr.clone());
        self.own.failures().remove(&device);
        let mut devices = self.own.devices();
        devices.retain(|d| d.addr.id != device);
        // The last one met first.
        devices.insert(0, OwnDevice { addr, system: hello.system, synced_at_ms: Some(now_ms()) });
        devices.truncate(MAX_DEVICES);
        self.save_own(&devices);
    }

    fn forget(
        &self,
        device: &PublicKey,
    ) {
        let mut devices = self.own.devices();
        devices.retain(|d| d.addr.id != *device);
        self.save_own(&devices);
    }

    fn save_own(
        &self,
        devices: &[OwnDevice],
    ) {
        if let Some(store) = &self.store
            && let Err(e) = store.save_own_devices(devices)
        {
            self.log(JournalKind::Error { message: e.to_string() });
        }
    }

    /// Host side.
    pub(super) async fn accept_own(
        self: Arc<Self>,
        conn: Connection,
    ) -> Result<()> {
        let Some(data) = self.own.data.get().filter(|_| self.is_up()) else {
            conn.close(0u32.into(), b"offline");
            return Ok(());
        };
        let exchange = async {
            let (mut send, mut recv) = conn.accept_bi().await.map_err(network)?;
            let hello: Hello = read(&mut recv, MAX_HELLO).await?;
            if !self.is_mine(&conn, &hello.cert) {
                conn.close(NOT_MINE.into(), b"not a device of this person");
                self.log(JournalKind::Refused { reason: "not one of my devices".into() });
                return Ok(());
            }
            let mine = ledger_of(data).await?;
            write(&mut send, &self.own_hello(mine.digests())).await?;
            let known: Known = read(&mut recv, MAX_FRAME).await?;
            if !known.buckets.is_empty() {
                let have = mine.have(&known.buckets);
                write(&mut send, &Known { buckets: Vec::new(), have }).await?;
                write_items(&mut send, mine.missing(&known.buckets, &known.have)).await?;
                take_in(data, read_items(&mut recv).await?).await?;
            }
            self.met(hello);
            // Tells the client that everything was written, and waits for it to hang up.
            write(&mut send, &true).await?;
            let _ = tokio::time::timeout(CONNECT_TIMEOUT, conn.closed()).await;
            Ok(())
        };
        tokio::time::timeout(EXCHANGE_TIMEOUT, exchange).await.map_err(network)?
    }

    /// Client side.
    async fn exchange_with(
        &self,
        data: &Arc<dyn Personal>,
        addr: EndpointAddr,
    ) -> Result<()> {
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, self.endpoint.connect(addr, ALPN))
            .await
            .map_err(network)?
            .map_err(network)?;
        let exchange = async {
            let (mut send, mut recv) = conn.open_bi().await.map_err(network)?;
            write(&mut send, &self.own_hello(Vec::new())).await?;
            let hello: Hello = read(&mut recv, MAX_HELLO).await?;
            if !self.is_mine(&conn, &hello.cert) {
                self.forget(&conn.remote_id());
                return Err(Error::Protocol("not one of my devices".into()));
            }
            let mine = ledger_of(data).await?;
            let buckets = mine.differing(&hello.digests);
            let have = mine.have(&buckets);
            write(&mut send, &Known { buckets: buckets.clone(), have }).await?;
            if !buckets.is_empty() {
                let theirs: Known = read(&mut recv, MAX_FRAME).await?;
                // Both send at once: each reads while it writes, whatever the sizes.
                let (sent, received) = tokio::join!(
                    write_items(&mut send, mine.missing(&buckets, &theirs.have)),
                    read_items(&mut recv)
                );
                sent?;
                take_in(data, received?).await?;
            }
            let _: bool = read(&mut recv, MAX_FRAME).await?;
            self.met(hello);
            Ok(())
        };
        let result = tokio::time::timeout(EXCHANGE_TIMEOUT, exchange).await;
        // It became someone else's, or this device did.
        if let Some(ConnectionError::ApplicationClosed(closed)) = conn.close_reason()
            && closed.error_code == NOT_MINE.into()
        {
            self.forget(&conn.remote_id());
        }
        conn.close(0u32.into(), b"done");
        result.map_err(network)?
    }
}

impl Node {
    /// From now on, this data is kept alike on every device of this person.
    pub fn follow_own_devices(
        &self,
        data: Arc<dyn Personal>,
    ) {
        // A second call would change what is being exchanged: it is ignored.
        let _ = self.inner.own.data.set(data);
    }

    /// Exchanges with each of the other devices; `force` also tries those that did not answer
    /// lately. Returns how many were reached.
    pub async fn sync_own_devices(
        &self,
        force: bool,
    ) -> usize {
        let Some(data) = self.inner.own.data.get().filter(|_| self.is_online()) else {
            return 0;
        };
        let now = now_ms();
        let tasks = self
            .inner
            .own_addrs()
            .into_iter()
            .filter(|addr| force || !self.inner.own.resting(&addr.id, now))
            .map(|addr| {
                let (inner, data) = (self.inner.clone(), data.clone());
                tokio::spawn(async move {
                    let device = addr.id;
                    let done = inner.exchange_with(&data, addr).await;
                    if done.is_err() {
                        let mut failures = inner.own.failures();
                        let entry = failures.entry(device).or_default();
                        *entry = (entry.0.saturating_add(1), now_ms());
                    }
                    done.is_ok()
                })
            })
            .collect::<Vec<_>>();
        let mut reached = 0;
        for task in tasks {
            reached += usize::from(task.await.unwrap_or(false));
        }
        reached
    }

    /// The other devices of this person.
    pub fn own_devices(&self) -> Vec<OwnDeviceStatus> {
        let met = self.inner.own.devices().clone();
        self.inner
            .own_addrs()
            .into_iter()
            .map(|addr| {
                let met = met.iter().find(|d| d.addr.id == addr.id);
                OwnDeviceStatus {
                    device: addr.id,
                    system: met.map(|d| d.system.clone()).unwrap_or_default(),
                    synced_at_ms: met.and_then(|d| d.synced_at_ms),
                }
            })
            .collect()
    }

    /// The address of this device, to give to the one being paired.
    pub fn address_card(&self) -> Result<String> {
        Ok(serde_json::to_string(&self.addr())?)
    }
}
