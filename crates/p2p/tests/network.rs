//! Two real devices (two iroh nodes on the loopback, with no relay or directory) edit the
//! same playlist, offline then online, and converge.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_p2p::store::Store;
use mixtape_p2p::{Error, Identity, LinkKind, NetworkConfig, Node, PlaylistId, Role};

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::Spotify, id);
    t.title = Some(format!("Title {id}"));
    t.artist = Some("Artist".into());
    t
}

async fn node(
    pseudo: &str,
    store: Option<Store>,
    identity: Option<Identity>,
) -> Node {
    Node::spawn(
        identity.unwrap_or_else(Identity::generate),
        Some(pseudo.into()),
        NetworkConfig::local_only(),
        store,
    )
    .await
    .expect("node startup")
}

/// Waits until a condition becomes true (broadcast is asynchronous).
async fn eventually(
    what: &str,
    mut f: impl FnMut() -> bool,
) {
    for _ in 0..200 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timed out: {what}");
}

fn ids(
    n: &Node,
    id: &PlaylistId,
) -> Vec<String> {
    n.playlist(id)
        .map(|v| v.tracks.into_iter().map(|t| t.track.id).collect())
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_edit_offline_then_converge_online() {
    let ines = node("Ines", None, None).await;
    let bob = node("Bob", None, None).await;

    let id = ines.create_playlist("Evening drive").unwrap();
    for t in ["a", "b", "c"] {
        ines.push_track(&id, &track(t)).unwrap();
    }
    let link = ines.invite(&id, Role::Editor, Duration::from_secs(3600), false).unwrap();
    assert_eq!(bob.join(&link).await.unwrap(), id);
    eventually("Bob receives the playlist", || ids(&bob, &id) == ["a", "b", "c"]).await;

    // Online: an edit propagates live.
    bob.push_track(&id, &track("live")).unwrap();
    eventually("Ines sees Bob's addition", || ids(&ines, &id).contains(&"live".into())).await;
    let diag = ines.diagnostics();
    assert!(diag.peers.iter().any(|p| p.link == LinkKind::Direct), "{diag:#?}");

    // Offline: each edits on their own side.
    ines.set_online(false).await;
    bob.set_online(false).await;
    ines.push_track(&id, &track("d")).unwrap();
    ines.move_track(&id, 0, 2).unwrap();
    bob.remove_track(&id, 1).unwrap();
    bob.push_track(&id, &track("e")).unwrap();
    bob.set_title(&id, "Evening drive (v2)").unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_ne!(ines.deep_value(&id), bob.deep_value(&id), "nothing goes through offline");

    // Back online: catch-up by version vectors, convergence.
    ines.set_online(true).await;
    bob.set_online(true).await;
    eventually("convergence", || ines.deep_value(&id) == bob.deep_value(&id)).await;
    let merged = ids(&ines, &id);
    for expected in ["d", "e", "live"] {
        assert!(merged.contains(&expected.to_string()), "{expected} missing: {merged:?}");
    }
    assert!(!merged.contains(&"b".to_string()));
    assert_eq!(ines.playlist(&id).unwrap().title, "Evening drive (v2)");
    let members = ines.playlist(&id).unwrap().members;
    assert_eq!(members.len(), 2);
    assert_eq!(members[1].pseudo.as_deref(), Some("Bob"));

    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn friends_keep_syncing_when_the_owner_is_away() {
    let ines = node("Ines", None, None).await;
    let bob = node("Bob", None, None).await;
    let carol = node("Carol", None, None).await;
    let id = ines.create_playlist("Samedi").unwrap();
    ines.push_track(&id, &track("a")).unwrap();
    let link_bob = ines.invite(&id, Role::Editor, Duration::from_secs(3600), false).unwrap();
    bob.join(&link_bob).await.unwrap();
    eventually("Bob synced", || ids(&bob, &id) == ["a"]).await;
    let link_carol = ines.invite(&id, Role::Editor, Duration::from_secs(3600), false).unwrap();
    carol.join(&link_carol).await.unwrap();
    eventually("Carol synced", || ids(&carol, &id) == ["a"]).await;

    // Ines goes offline. Bob and Carol have never spoken and there is no directory: they
    // find each other through the addresses Ines relayed.
    ines.set_online(false).await;
    bob.push_track(&id, &track("b")).unwrap();
    carol.push_track(&id, &track("c")).unwrap();
    tokio::join!(bob.sync_now(), carol.sync_now());
    eventually("Bob and Carol converge without Ines", || {
        bob.deep_value(&id) == carol.deep_value(&id) && ids(&bob, &id).len() == 3
    })
    .await;

    // When Ines returns, she catches up on everything.
    ines.set_online(true).await;
    eventually("Ines catches up", || ines.deep_value(&id) == bob.deep_value(&id)).await;
    ines.shutdown().await;
    bob.shutdown().await;
    carol.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn expired_or_forged_invites_are_refused() {
    let ines = node("Ines", None, None).await;
    let bob = node("Bob", None, None).await;
    let id = ines.create_playlist("Private").unwrap();
    let expired = ines.invite(&id, Role::Editor, Duration::ZERO, false).unwrap();
    assert!(matches!(bob.join(&expired).await, Err(Error::InviteExpired)));
    assert!(bob.join("mixtape://join/nimporte-quoi").await.is_err());
    assert!(bob.playlists().is_empty());

    // A reader joins, but cannot modify anything.
    let reader = ines.invite(&id, Role::Reader, Duration::from_secs(60), false).unwrap();
    bob.join(&reader).await.unwrap();
    assert!(matches!(bob.push_track(&id, &track("x")), Err(Error::Forbidden(_))));
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_copy_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let identity = Identity::generate();
    let n = node("Ines", Some(Store::open(dir.path()).unwrap()), Some(identity.clone())).await;
    let id = n.create_playlist("Kept").unwrap();
    n.push_track(&id, &track("a")).unwrap();
    n.shutdown().await;

    let n2 = node("Ines", Some(Store::open(dir.path()).unwrap()), Some(identity)).await;
    assert_eq!(ids(&n2, &id), ["a"]);
    assert_eq!(n2.playlist(&id).unwrap().my_role, Some(Role::Owner));
    n2.push_track(&id, &track("b")).unwrap();
    assert_eq!(ids(&n2, &id), ["a", "b"]);
    n2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn friends_playlists_are_offered_and_links_can_be_revoked() {
    let ines = node("Ines", None, None).await;
    let bob = node("Bob", None, None).await;
    let shared = ines.create_playlist("Commune").unwrap();
    let link = ines.invite(&shared, Role::Editor, Duration::from_secs(3600), false).unwrap();
    bob.join(&link).await.unwrap();
    // A second playlist, visible to friends: Bob is offered it.
    let friends = ines.create_playlist("For friends").unwrap();
    let mut settings = ines.playlist(&friends).unwrap().settings;
    settings.visibility = mixtape_p2p::Visibility::Friends;
    ines.set_settings(&friends, &settings).unwrap();
    ines.offer(&friends, bob.identity().user(), Role::Editor).unwrap();
    eventually("Bob receives the offer", || bob.offers().iter().any(|o| o.playlist == friends))
        .await;
    let offer = bob.offers().into_iter().find(|o| o.playlist == friends).unwrap();
    assert_eq!(bob.join(&offer.to_link()).await.unwrap(), friends);

    // Revocation: the link issued before no longer admits anyone; Bob stays.
    assert!(ines.active_links(&shared) >= 1);
    ines.revoke_links(&shared).unwrap();
    assert_eq!(ines.active_links(&shared), 0);
    let carol = node("Carol", None, None).await;
    assert!(carol.join(&link).await.is_err(), "link revoked");
    assert!(
        ines.playlist(&shared)
            .unwrap()
            .members
            .iter()
            .any(|m| m.user == bob.identity().user())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_rejoin_keeps_the_local_copy_and_long_histories_arrive() {
    let ines = node("Ines", None, None).await;
    let bob = node("Bob", None, None).await;
    let id = ines.create_playlist("Long").unwrap();
    // More updates than one frame can carry: the send is split.
    for i in 0..600 {
        ines.push_track(&id, &track(&format!("t{i}"))).unwrap();
    }
    let link = ines.invite(&id, Role::Editor, Duration::from_secs(3600), false).unwrap();
    bob.join(&link).await.unwrap();
    eventually("Bob receives the 600 tracks", || ids(&bob, &id).len() == 600).await;

    // Host unreachable: rejoining fails, Bob's copy stays.
    ines.set_online(false).await;
    bob.set_online(false).await;
    bob.set_online(true).await;
    assert!(bob.join(&link).await.is_err());
    assert_eq!(ids(&bob, &id).len(), 600, "the local copy is not erased");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_network_journal_is_bounded() {
    let n = node("Alone", None, None).await;
    for i in 0..260 {
        n.set_online(i % 2 == 0).await;
    }
    let journal = n.journal();
    assert!(!journal.is_empty());
    assert!(journal.len() <= 200, "{}", journal.len());
}
