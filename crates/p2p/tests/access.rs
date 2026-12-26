//! Rights between real devices (iroh nodes on the loopback): removal, ban, demotion,
//! single-use links, ownership transfer, leaving and undoing.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_p2p::store::Store;
use mixtape_p2p::{Identity, NetworkConfig, Node, PlaylistId, Role};

const HOUR: Duration = Duration::from_secs(3600);

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::Spotify, id);
    t.title = Some(format!("Title {id}"));
    t.artist = Some("Artist".into());
    t
}

async fn spawn(
    pseudo: &str,
    identity: Identity,
    store: Option<Store>,
) -> Node {
    Node::spawn(identity, Some(pseudo.into()), NetworkConfig::local_only(), store)
        .await
        .expect("node startup")
}

async fn node(pseudo: &str) -> Node {
    spawn(pseudo, Identity::generate(), None).await
}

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

fn role(
    n: &Node,
    id: &PlaylistId,
) -> Option<Role> {
    n.playlist(id).and_then(|v| v.my_role)
}

/// A playlist of `owner` holding one track, joined by `guest` as editor.
async fn shared(
    owner: &Node,
    guest: &Node,
) -> PlaylistId {
    let id = owner.create_playlist("Shared").unwrap();
    owner.push_track(&id, &track("a")).unwrap();
    let link = owner.invite(&id, Role::Editor, HOUR, false).unwrap();
    guest.join(&link).await.unwrap();
    eventually("guest synced", || ids(guest, &id) == ["a"]).await;
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_banned_member_cannot_come_back_with_an_old_link() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = ines.create_playlist("Shared").unwrap();
    let link = ines.invite(&id, Role::Editor, HOUR, false).unwrap();
    bob.join(&link).await.unwrap();
    let user = bob.identity().user();

    ines.ban(&id, user).unwrap();
    assert_eq!(ines.banned(&id), [user]);
    // Let Bob notice the closed connection, or `join` would reuse the dying one.
    eventually("Bob is disconnected", || bob.connected_devices() == 0).await;
    assert!(bob.join(&link).await.is_err(), "the old link must not readmit");
    assert!(ines.offer(&id, user, Role::Editor).is_err());
    assert!(ines.playlist(&id).unwrap().members.iter().all(|m| m.user != user));

    // Whatever Bob still does locally never reaches the owner.
    let _ = bob.push_track(&id, &track("intruder"));
    bob.sync_now().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(ids(&ines, &id).is_empty());

    ines.unban(&id, user);
    assert!(ines.banned(&id).is_empty());
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_demoted_editor_stops_editing() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;

    ines.set_role(&id, bob.identity().user(), Some(Role::Reader)).unwrap();
    eventually("Bob learns he is a reader", || role(&bob, &id) == Some(Role::Reader)).await;
    assert!(bob.push_track(&id, &track("b")).is_err());

    // A reader still receives what the owner adds.
    ines.push_track(&id, &track("c")).unwrap();
    eventually("Bob keeps receiving", || ids(&bob, &id) == ["a", "c"]).await;
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_owner_manages_members_and_links() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;
    let owner = ines.identity().user();

    assert!(bob.invite(&id, Role::Editor, HOUR, false).is_err());
    assert!(bob.set_role(&id, owner, None).is_err());
    assert!(bob.ban(&id, owner).is_err());
    assert!(bob.revoke_links(&id).is_err());
    assert!(bob.banned(&id).is_empty(), "a refused ban leaves no trace");
    assert_eq!(role(&ines, &id), Some(Role::Owner));
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_single_use_link_admits_one_person_only() {
    let ines = node("Ines").await;
    // Concurrent uses are settled by the smaller key: give the late comer that key, so
    // that arriving second is the only thing that can keep them out.
    let (mut first, mut late) = (Identity::generate(), Identity::generate());
    if first.user().as_bytes() < late.user().as_bytes() {
        std::mem::swap(&mut first, &mut late);
    }
    let bob = spawn("Bob", first, None).await;
    let carol = spawn("Carol", late, None).await;
    let id = ines.create_playlist("Once").unwrap();
    let link = ines.invite(&id, Role::Editor, HOUR, true).unwrap();
    bob.join(&link).await.unwrap();

    assert!(carol.join(&link).await.is_err(), "the link was already used");
    let members = ines.playlist(&id).unwrap().members;
    assert!(members.iter().any(|m| m.user == bob.identity().user()), "Bob was evicted");
    assert!(members.iter().all(|m| m.user != carol.identity().user()));
    ines.shutdown().await;
    bob.shutdown().await;
    carol.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ownership_can_be_handed_over() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;

    ines.transfer(&id, bob.identity().user()).unwrap();
    eventually("Bob becomes owner", || role(&bob, &id) == Some(Role::Owner)).await;
    assert_eq!(role(&ines, &id), Some(Role::Editor));
    assert!(ines.invite(&id, Role::Editor, HOUR, false).is_err());
    assert!(bob.invite(&id, Role::Editor, HOUR, false).is_ok());
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leaving_and_banning_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let identity = Identity::generate();
    let store = || Some(Store::open(dir.path()).unwrap());
    let n = spawn("Ines", identity.clone(), store()).await;
    let left = n.create_playlist("Left").unwrap();
    let kept = n.create_playlist("Kept").unwrap();
    let other = Identity::generate().user();
    n.ban(&kept, other).unwrap();
    n.leave(&left).unwrap();
    n.shutdown().await;

    let n = spawn("Ines", identity, store()).await;
    assert!(n.playlist(&left).is_none());
    assert!(n.playlist(&kept).is_some());
    assert_eq!(n.banned(&kept), [other]);
    n.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_undone_addition_disappears_for_everyone() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;
    bob.push_track(&id, &track("oops")).unwrap();
    eventually("Ines sees the addition", || ids(&ines, &id) == ["a", "oops"]).await;

    let added = ines
        .activity(&id)
        .into_iter()
        .find(|a| a.author == bob.identity().user() && a.undo.is_some())
        .expect("Bob's addition is in the feed");
    ines.undo(&id, &added.id).unwrap();
    eventually("both are back to one track", || {
        ids(&ines, &id) == ["a"] && ids(&bob, &id) == ["a"]
    })
    .await;
    assert!(ines.undo(&id, "no-such-activity").is_err());
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removed_member_is_told_at_once() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;

    ines.set_role(&id, bob.identity().user(), None).unwrap();
    eventually("Bob learns he is out", || role(&bob, &id).is_none()).await;
    assert!(bob.push_track(&id, &track("b")).is_err());
    assert_eq!(ids(&bob, &id), ["a"], "what was already received stays");
    eventually("they stop talking", || ines.connected_devices() == 0).await;
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_removed_while_away_is_told_when_back() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;

    bob.set_online(false).await;
    eventually("Ines sees Bob leave", || ines.connected_devices() == 0).await;
    ines.set_role(&id, bob.identity().user(), None).unwrap();
    assert_eq!(role(&bob, &id), Some(Role::Editor), "no news yet");

    bob.set_online(true).await;
    bob.sync_now().await;
    eventually("Bob learns he is out", || role(&bob, &id).is_none()).await;
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_single_use_link_still_works_for_its_owner_of_the_slot() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = ines.create_playlist("Once").unwrap();
    let link = ines.invite(&id, Role::Editor, HOUR, true).unwrap();
    bob.join(&link).await.unwrap();
    bob.leave(&id).unwrap();
    eventually("Ines sees Bob leave", || ines.connected_devices() == 0).await;

    bob.join(&link).await.unwrap();
    assert_eq!(role(&bob, &id), Some(Role::Editor));
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_does_not_spend_a_single_use_link() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let carol = node("Carol").await;
    let id = shared(&ines, &bob).await;
    let link = ines.invite(&id, Role::Editor, HOUR, true).unwrap();

    bob.join(&link).await.unwrap();
    carol.join(&link).await.unwrap();
    assert_eq!(role(&carol, &id), Some(Role::Editor));
    ines.shutdown().await;
    bob.shutdown().await;
    carol.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reader_link_gives_no_editing() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = ines.create_playlist("Read me").unwrap();
    ines.push_track(&id, &track("a")).unwrap();
    let link = ines.invite(&id, Role::Reader, HOUR, false).unwrap();
    bob.join(&link).await.unwrap();
    eventually("Bob synced", || ids(&bob, &id) == ["a"]).await;

    assert_eq!(role(&bob, &id), Some(Role::Reader));
    assert!(bob.push_track(&id, &track("b")).is_err());
    assert!(bob.remove_track(&id, 0).is_err());
    assert!(bob.set_title(&id, "Mine").is_err());
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn removals_reordering_and_titles_reach_the_others() {
    let ines = node("Ines").await;
    let bob = node("Bob").await;
    let id = shared(&ines, &bob).await;

    ines.push_track(&id, &track("b")).unwrap();
    ines.push_track(&id, &track("c")).unwrap();
    eventually("Bob has all", || ids(&bob, &id) == ["a", "b", "c"]).await;
    bob.move_track(&id, 2, 0).unwrap();
    eventually("Ines sees the move", || ids(&ines, &id) == ["c", "a", "b"]).await;
    ines.remove_track(&id, 1).unwrap();
    ines.set_title(&id, "Renamed").unwrap();
    eventually("Bob sees the rest", || {
        ids(&bob, &id) == ["c", "b"] && bob.playlist(&id).is_some_and(|v| v.title == "Renamed")
    })
    .await;
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_name_is_used_by_the_next_playlists() {
    let node = Node::spawn(Identity::generate(), None, NetworkConfig::local_only(), None)
        .await
        .expect("node startup");
    let owner = |id: &PlaylistId| node.playlist(id).unwrap().members[0].pseudo.clone();
    let before = node.create_playlist("Before").unwrap();
    node.set_pseudo(Some("Sacha".into()));
    let after = node.create_playlist("After").unwrap();
    assert_eq!(owner(&before), None, "signed without a name");
    assert_eq!(owner(&after).as_deref(), Some("Sacha"));
}
