//! Le nœud avec son propre runtime tokio, pour une application qui n'en a pas
//! (GPUI a son exécuteur à lui). Les appels asynchrones passent par
//! [`Service::block_on`], à faire depuis un fil d'arrière-plan.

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
    /// Événements porteurs d'une donnée (invitation, commande d'un invité…),
    /// relevés par l'interface à son rythme.
    events: Arc<Mutex<Vec<Event>>>,
}

/// Au-delà, les plus anciens événements non relevés sont oubliés.
const MAX_PENDING_EVENTS: usize = 256;

impl Service {
    /// Démarre avec les clés du coffre de l'OS et la copie locale par défaut.
    pub fn start(
        config: NetworkConfig,
        pseudo: Option<String>,
    ) -> Result<Self> {
        let identity = Identity::load_or_create(&OsKeyStore as &dyn KeyStore)?;
        let dir = Store::default_dir()
            .ok_or_else(|| Error::Config("dossier de données introuvable".into()))?;
        Self::start_with(identity, config, pseudo, Some(Store::open(dir)?))
    }

    #[allow(clippy::expect_used, reason = "un verrou empoisonné est un bogue")]
    pub fn start_with(
        identity: Identity,
        config: NetworkConfig,
        pseudo: Option<String>,
        store: Option<Store>,
    ) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("mixtape-sync")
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
                        let mut q = queue.lock().expect("file d'événements empoisonnée");
                        if q.len() >= MAX_PENDING_EVENTS {
                            q.remove(0);
                        }
                        q.push(e);
                    }
                    // Un retard (messages perdus) compte aussi comme un changement.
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

    /// Exécute une opération asynchrone du nœud et attend son résultat.
    /// À appeler hors du fil de l'interface.
    #[allow(clippy::expect_used, reason = "le runtime n'est arrêté qu'à la destruction du service")]
    pub fn block_on<F: Future>(
        &self,
        f: F,
    ) -> F::Output {
        self.runtime.as_ref().expect("runtime arrêté").block_on(f)
    }

    /// Vrai si quelque chose a changé depuis le dernier appel (playlists,
    /// pairs, connexion) : l'interface relit alors son instantané.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::SeqCst)
    }

    /// Événements arrivés depuis le dernier appel, dans l'ordre.
    #[allow(clippy::expect_used, reason = "un verrou empoisonné est un bogue")]
    pub fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.lock().expect("file d'événements empoisonnée"))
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
