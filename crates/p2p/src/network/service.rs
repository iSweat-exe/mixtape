//! The node with its own tokio runtime, for an application that has none (the engine runs
//! on plain threads). Async calls go through [`Service::block_on`], to be made from a background
//! thread.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::config::NetworkConfig;
use crate::keys::{Identity, KeyStore, OsKeyStore};
use crate::node::{Event, Node};
use crate::store::Store;
use crate::{Error, Result};

#[derive(Debug)]
pub struct Service {
    runtime: Option<tokio::runtime::Runtime>,
    node: Node,
    dirty: Arc<AtomicBool>,
    /// Events carrying data (invitation, guest command…), read by the UI at its own pace.
    events: Arc<Mutex<Vec<Event>>>,
}

/// Beyond this, the oldest unread events are dropped.
const MAX_PENDING_EVENTS: usize = 256;

impl Service {
    /// Starts with the keys from the OS keychain and the default local copy.
    pub fn start(
        config: NetworkConfig,
        pseudo: Option<String>,
    ) -> Result<Self> {
        let identity = Identity::load_or_create(&OsKeyStore as &dyn KeyStore)?;
        let dir =
            Store::default_dir().ok_or_else(|| Error::Config("data directory not found".into()))?;
        Self::start_with(identity, config, pseudo, Some(Store::open(dir)?))
    }

    #[allow(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn start_with(
        identity: Identity,
        config: NetworkConfig,
        pseudo: Option<String>,
        store: Option<Store>,
    ) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("mixtape-p2p")
            .enable_all()
            .build()?;
        let node = runtime.block_on(Node::spawn(identity, pseudo, config, store))?;
        let dirty = Arc::new(AtomicBool::new(true));
        let pending = Arc::new(Mutex::new(Vec::new()));
        let mut rx = node.subscribe();
        let flag = dirty.clone();
        let queue = pending.clone();
        runtime.spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match rx.recv().await {
                    Ok(e) => {
                        let mut q = queue.lock().expect("event queue poisoned");
                        if q.len() >= MAX_PENDING_EVENTS {
                            q.remove(0);
                        }
                        q.push(e);
                    }
                    // A lag (lost messages) also counts as a change.
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
                flag.store(true, Ordering::SeqCst);
            }
        });
        Ok(Self { runtime: Some(runtime), node, dirty, events: pending })
    }

    pub fn node(&self) -> &Node {
        &self.node
    }

    /// Runs an async node operation and waits for its result.
    /// Call from outside the UI thread.
    #[allow(
        clippy::expect_used,
        reason = "the runtime is only stopped when the service is dropped"
    )]
    pub fn block_on<F: Future>(
        &self,
        f: F,
    ) -> F::Output {
        self.runtime.as_ref().expect("runtime stopped").block_on(f)
    }

    /// True if something changed since the last call (playlists, peers, connection): the UI
    /// then re-reads its snapshot.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::SeqCst)
    }

    /// Events received since the last call, in order.
    #[allow(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.lock().expect("event queue poisoned"))
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if let Some(rt) = self.runtime.take() {
            let node = self.node.clone();
            rt.block_on(async move { node.shutdown().await });
            rt.shutdown_background();
        }
    }
}
