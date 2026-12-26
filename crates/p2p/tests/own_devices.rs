//! Two devices of one person (two iroh nodes on the loopback) keep the same items; a device of
//! someone else gets nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};

use iroh::SecretKey;
use mixtape_p2p::personal::{Items, Ledger, Personal};
use mixtape_p2p::store::Store;
use mixtape_p2p::{Identity, NetworkConfig, Node};

#[derive(Default)]
struct Memory(Mutex<Ledger>);

impl Personal for Memory {
    fn ledger(&self) -> Ledger {
        self.0.lock().unwrap().clone()
    }
    fn take_in(
        &self,
        items: Items,
    ) {
        self.0.lock().unwrap().merge(items);
    }
}

impl Memory {
    fn change(
        &self,
        key: &str,
        value: Option<&str>,
        now: u64,
    ) {
        self.0.lock().unwrap().change(key.into(), value.map(str::to_owned), now);
    }
    fn value(
        &self,
        key: &str,
    ) -> Option<String> {
        self.0.lock().unwrap().get(key)?.value.clone()
    }
}

struct Device {
    node: Node,
    data: Arc<Memory>,
    _dir: tempfile::TempDir,
}

/// A device of `user`, which already knows the address of `knows`.
async fn device(
    user: &SecretKey,
    knows: Option<&Node>,
) -> Device {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    if let Some(other) = knows {
        store.add_own_device(&other.address_card().unwrap()).unwrap();
    }
    let identity = Identity::from_keys(SecretKey::generate(), user.clone());
    let node = Node::spawn(identity, None, NetworkConfig::local_only(), Some(store))
        .await
        .expect("node startup");
    let data = Arc::new(Memory::default());
    node.follow_own_devices(data.clone());
    Device { node, data, _dir: dir }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn my_devices_end_up_alike_in_both_directions() {
    let me = SecretKey::generate();
    let computer = device(&me, None).await;
    let phone = device(&me, Some(&computer.node)).await;
    // More than one frame of items.
    for i in 0..5_000 {
        computer.data.change(&format!("listen/{i}"), Some("a track"), i);
    }
    computer.data.change("like/a", Some("a"), 10);
    phone.data.change("like/a", None, 20);
    phone.data.change("like/b", Some("b"), 10);

    assert_eq!(phone.node.sync_own_devices(false).await, 1);
    assert_eq!(phone.data.ledger(), computer.data.ledger());
    assert_eq!(computer.data.value("like/a"), None);
    assert_eq!(phone.data.value("listen/4999").as_deref(), Some("a track"));

    // The computer now knows the phone, and can start an exchange itself.
    let known = computer.node.own_devices();
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].device, phone.node.identity().device());
    assert!(known[0].synced_at_ms.is_some());
    computer.data.change("like/c", Some("c"), 30);
    assert_eq!(computer.node.sync_own_devices(false).await, 1);
    assert_eq!(phone.data.value("like/c").as_deref(), Some("c"));

    computer.node.shutdown().await;
    phone.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_of_someone_else_gets_nothing_and_gives_nothing() {
    let computer = device(&SecretKey::generate(), None).await;
    let stranger = device(&SecretKey::generate(), Some(&computer.node)).await;
    computer.data.change("like/a", Some("secret"), 10);
    stranger.data.change("like/b", Some("planted"), 10);

    assert_eq!(stranger.node.sync_own_devices(true).await, 0);
    assert_eq!(stranger.data.value("like/a"), None);
    assert_eq!(computer.data.value("like/b"), None);
    assert!(computer.node.own_devices().is_empty());
    assert!(stranger.node.own_devices().is_empty(), "it is not asked again");

    computer.node.shutdown().await;
    stranger.node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn offline_nothing_is_exchanged_and_an_absent_device_is_left_to_rest() {
    let me = SecretKey::generate();
    let computer = device(&me, None).await;
    let phone = device(&me, Some(&computer.node)).await;
    phone.data.change("like/a", Some("a"), 10);

    phone.node.set_online(false).await;
    assert_eq!(phone.node.sync_own_devices(true).await, 0);
    phone.node.set_online(true).await;
    computer.node.set_online(false).await;
    assert_eq!(phone.node.sync_own_devices(false).await, 0);
    computer.node.set_online(true).await;
    // It just failed: only a request from the person tries again at once.
    assert_eq!(phone.node.sync_own_devices(false).await, 0);
    assert_eq!(phone.node.sync_own_devices(true).await, 1);
    assert_eq!(computer.data.value("like/a").as_deref(), Some("a"));

    computer.node.shutdown().await;
    phone.node.shutdown().await;
}
