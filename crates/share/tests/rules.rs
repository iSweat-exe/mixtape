//! Rules of the shared document, without network: roles, quarantine, arrival
//! order, and the Loro rule for a concurrent delete versus a move.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mixtape_core::{ProviderId, TrackRef};
use mixtape_share::acl::AclBody;
use mixtape_share::update::peer_id_of;
use mixtape_share::{Identity, RejectReason, Role, SharedPlaylist, SignedUpdate};

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::YtMusic, id);
    t.title = Some(format!("Title {id}"));
    t.artist = Some("Artist".into());
    t.duration_ms = Some(200_000);
    t
}

fn ids(pl: &SharedPlaylist) -> Vec<String> {
    pl.tracks().into_iter().map(|t| t.track.id).collect()
}

/// Full exchange between two copies, in both directions.
fn sync(
    a: &mut SharedPlaylist,
    b: &mut SharedPlaylist,
) {
    let acl_a: Vec<_> = a.acl_entries().cloned().collect();
    let acl_b: Vec<_> = b.acl_entries().cloned().collect();
    a.ingest_acl(acl_b).unwrap();
    b.ingest_acl(acl_a).unwrap();
    let to_b = a.missing_for(&b.version_vector());
    let to_a = b.missing_for(&a.version_vector());
    b.ingest_updates(to_b).unwrap();
    a.ingest_updates(to_a).unwrap();
}

/// Owner and editor sharing a playlist of three tracks.
fn owner_and_editor() -> (Identity, SharedPlaylist, Identity, SharedPlaylist) {
    let owner_id = Identity::generate();
    let (mut owner, _, _) =
        SharedPlaylist::create(owner_id.clone(), "Evening drive", Some("Ines".into())).unwrap();
    for id in ["a", "b", "c"] {
        owner.push_track(&track(id)).unwrap();
    }
    let bob_id = Identity::generate();
    let cap = owner.invite(Role::Editor, 60_000, false).unwrap();
    let join = SharedPlaylist::join_entry(&bob_id, cap, Some("Bob".into()));
    owner.ingest_acl([join.clone()]).unwrap();
    let mut bob = SharedPlaylist::from_parts(*owner.id(), bob_id.clone(), [join], []).unwrap();
    sync(&mut owner, &mut bob);
    assert_eq!(ids(&bob), ["a", "b", "c"]);
    (owner_id, owner, bob_id, bob)
}

/// Valid, signed update, built outside the `SharedPlaylist` safeguards.
fn forged_update(
    author: &Identity,
    pl: &SharedPlaylist,
) -> SignedUpdate {
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(peer_id_of(&author.device())).unwrap();
    doc.get_text("title").insert(0, "Hacked ").unwrap();
    doc.commit();
    let end = *doc.oplog_vv().get(&peer_id_of(&author.device())).unwrap();
    let payload = doc.export(loro::ExportMode::all_updates()).unwrap();
    SignedUpdate::sign(*pl.id(), author.cert().clone(), author.device_secret(), 0, end, payload)
}

#[test]
fn offline_edits_merge_and_converge() {
    let (_, mut owner, _, mut bob) = owner_and_editor();
    owner.push_track(&track("d")).unwrap();
    owner.move_track(0, 2).unwrap();
    bob.remove_track(1).unwrap();
    bob.push_track(&track("e")).unwrap();
    bob.set_title("Evening drive (v2)").unwrap();
    assert_ne!(owner.deep_value(), bob.deep_value());

    sync(&mut owner, &mut bob);
    assert_eq!(owner.deep_value(), bob.deep_value());
    let merged = ids(&owner);
    assert!(merged.contains(&"d".to_string()) && merged.contains(&"e".to_string()));
    assert!(!merged.contains(&"b".to_string()), "b removed by Bob");
    assert_eq!(owner.view().title, "Evening drive (v2)");
}

#[test]
fn readers_cannot_edit_and_forged_updates_are_quarantined() {
    let (_, mut owner, _, _) = owner_and_editor();
    let carol = Identity::generate();
    let cap = owner.invite(Role::Reader, 60_000, false).unwrap();
    let join = SharedPlaylist::join_entry(&carol, cap, Some("Carol".into()));
    owner.ingest_acl([join.clone()]).unwrap();
    let mut carol_pl = SharedPlaylist::from_parts(*owner.id(), carol.clone(), [join], []).unwrap();
    sync(&mut owner, &mut carol_pl);
    assert_eq!(carol_pl.my_role(), Some(Role::Reader));
    assert!(carol_pl.push_track(&track("x")).is_err(), "a reader does not modify");

    // Reader bypassing their app: signed, but rejected everywhere.
    let before = owner.deep_value();
    owner.ingest_updates([forged_update(&carol, &owner)]).unwrap();
    assert_eq!(owner.deep_value(), before);
    assert_eq!(owner.rejections()[0].reason, RejectReason::ReadOnly);

    // Unknown author: signed, but rejected. Admitting them later does not clear
    // what they did before: a granted role only applies going forward.
    let mallory = Identity::generate();
    owner.ingest_updates([forged_update(&mallory, &owner)]).unwrap();
    assert_eq!(owner.deep_value(), before);
    assert!(owner.rejections().iter().any(|r| r.reason == RejectReason::NotMember));
    owner.set_role(mallory.user(), Some(Role::Editor)).unwrap();
    assert!(!owner.view().title.contains("Hacked"));

    // Useful quarantine: edits that arrive before their author's `Join` wait,
    // then apply once the `Join` arrives.
    let dave = Identity::generate();
    let cap = owner.invite(Role::Editor, 60_000, false).unwrap();
    let join = SharedPlaylist::join_entry(&dave, cap, Some("Dave".into()));
    let mut dave_pl =
        SharedPlaylist::from_parts(*owner.id(), dave, [join.clone()], owner.updates().cloned())
            .unwrap();
    dave_pl.ingest_acl(owner.acl_entries().cloned()).unwrap();
    let early = dave_pl.push_track(&track("offline")).unwrap();
    owner.ingest_updates([early]).unwrap();
    assert!(!ids(&owner).contains(&"offline".to_string()));
    owner.ingest_acl([join]).unwrap();
    assert!(ids(&owner).contains(&"offline".to_string()));

    // Update altered in transit: rejected before any quarantine.
    let mut tampered = forged_update(&Identity::generate(), &owner);
    tampered.payload.push(0);
    assert!(owner.ingest_updates([tampered]).unwrap().is_empty());
}

#[test]
fn revocation_is_deterministic_whatever_the_arrival_order() {
    let (owner_id, mut owner, bob_id, mut bob) = owner_and_editor();
    bob.push_track(&track("before")).unwrap();
    sync(&mut owner, &mut bob);

    // The owner revokes Bob; Bob, offline, keeps editing.
    let revoke = owner.set_role(bob_id.user(), None).unwrap();
    bob.push_track(&track("after")).unwrap();

    // A third peer receives everything, in two opposite orders.
    let acl: Vec<_> = owner.acl_entries().cloned().collect();
    let mut updates: Vec<_> = owner.updates().chain(bob.updates()).cloned().collect();
    let viewer = Identity::generate();
    let forward =
        SharedPlaylist::from_parts(*owner.id(), viewer.clone(), acl.clone(), updates.clone())
            .unwrap();
    updates.reverse();
    let mut backward = SharedPlaylist::from_parts(*owner.id(), viewer, [], updates).unwrap();
    let mut acl_rev = acl;
    acl_rev.reverse();
    backward.ingest_acl(acl_rev).unwrap();

    assert_eq!(forward.deep_value(), backward.deep_value());
    let kept = ids(&forward);
    assert!(kept.contains(&"before".to_string()), "edits from before the revocation kept");
    assert!(!kept.contains(&"after".to_string()), "edits from after the revocation rejected");
    assert!(forward.rejections().iter().any(|r| r.reason == RejectReason::Revoked));
    assert!(matches!(revoke.body, AclBody::SetRole { role: None, .. }));
    let _ = owner_id;
}

/// Loro rule (`LoroMovableList`), checked here before being documented: a track
/// deleted on one side while the other moves it **reappears at its new position**,
/// for everyone. The move wins over the delete, with no duplicate. If Loro
/// changes this rule, this test fails.
#[test]
fn concurrent_delete_and_move_converge_to_moved() {
    let (_, mut owner, _, mut bob) = owner_and_editor();
    // "b" is at position 1. Ines deletes it; Bob, at the same time, moves it to the front.
    owner.remove_track(1).unwrap();
    bob.move_track(1, 0).unwrap();
    sync(&mut owner, &mut bob);
    assert_eq!(owner.deep_value(), bob.deep_value());
    assert_eq!(ids(&owner), ["b", "a", "c"]);

    // Deleting afterwards (no concurrency) removes it everywhere.
    owner.remove_track(0).unwrap();
    sync(&mut owner, &mut bob);
    assert_eq!(ids(&bob), ["a", "c"]);

    // Variant: two concurrent moves of the same track give a single final
    // position, identical for everyone.
    owner.move_track(0, 1).unwrap(); // a -> end
    bob.move_track(1, 0).unwrap(); // c -> start (so a -> end too)
    sync(&mut owner, &mut bob);
    assert_eq!(owner.deep_value(), bob.deep_value());
    assert_eq!(ids(&owner).len(), 2, "no duplicate");
}

#[test]
fn local_files_are_never_shared() {
    let (mut owner, _, _) = SharedPlaylist::create(Identity::generate(), "x", None).unwrap();
    assert!(
        owner
            .push_track(&TrackRef::new(ProviderId::Local, "C:/musique/a.flac"))
            .is_err()
    );
}
