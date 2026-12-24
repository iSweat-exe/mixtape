//! Single-use links, removals and the other owner-only rules, without any network.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mixtape_core::{ProviderId, TrackRef};
use mixtape_share::playlist::{PlaylistSettings, SharedPlaylist, Visibility};
use mixtape_share::{AclEntry, Identity, Role, SignedCapability};

const HOUR_MS: u64 = 3_600_000;

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::Spotify, id);
    t.title = Some(format!("Title {id}"));
    t
}

fn owned() -> (Identity, SharedPlaylist) {
    let me = Identity::generate();
    let (pl, _, _) = SharedPlaylist::create(me.clone(), "Mine", None).unwrap();
    (me, pl)
}

/// Two identities, the second one with the smaller user key.
fn late_one_is_smaller() -> (Identity, Identity) {
    let (mut first, mut late) = (Identity::generate(), Identity::generate());
    if first.user().as_bytes() < late.user().as_bytes() {
        std::mem::swap(&mut first, &mut late);
    }
    (first, late)
}

fn arrive(
    pl: &mut SharedPlaylist,
    who: &Identity,
    capability: &SignedCapability,
) -> AclEntry {
    let entry = SharedPlaylist::join_entry(who, capability.clone(), None);
    pl.ingest_acl([entry.clone()]).unwrap();
    entry
}

#[test]
fn a_confirmed_arrival_keeps_a_single_use_slot() {
    let (_, mut pl) = owned();
    let (first, late) = late_one_is_smaller();
    let link = pl.invite(Role::Editor, HOUR_MS, true).unwrap();
    arrive(&mut pl, &first, &link);
    let confirmation = pl.confirm_single_use().unwrap();
    assert_eq!(confirmation.len(), 1);

    arrive(&mut pl, &late, &link);
    assert_eq!(pl.acl().role(&first.user()), Some(Role::Editor));
    assert_eq!(pl.acl().role(&late.user()), None);
    assert!(pl.confirm_single_use().unwrap().is_empty(), "the slot is settled");
}

#[test]
fn every_peer_agrees_whatever_the_arrival_order() {
    let (owner, mut pl) = owned();
    let (first, late) = late_one_is_smaller();
    let link = pl.invite(Role::Editor, HOUR_MS, true).unwrap();
    arrive(&mut pl, &first, &link);
    pl.confirm_single_use().unwrap();
    arrive(&mut pl, &late, &link);

    let mut entries: Vec<AclEntry> = pl.acl_entries().cloned().collect();
    entries.reverse();
    let other = SharedPlaylist::from_parts(*pl.id(), owner, entries, []).unwrap();
    assert_eq!(other.acl().members(), pl.acl().members());
}

#[test]
fn only_the_owner_confirms_arrivals() {
    let (_, mut pl) = owned();
    let link = pl.invite(Role::Editor, HOUR_MS, true).unwrap();
    let bob = Identity::generate();
    arrive(&mut pl, &bob, &link);
    let entries: Vec<AclEntry> = pl.acl_entries().cloned().collect();
    let mut bobs = SharedPlaylist::from_parts(*pl.id(), bob, entries, []).unwrap();
    assert!(bobs.confirm_single_use().unwrap().is_empty());
}

#[test]
fn a_multi_use_link_needs_no_confirmation() {
    let (_, mut pl) = owned();
    let link = pl.invite(Role::Reader, HOUR_MS, false).unwrap();
    let (a, b) = (Identity::generate(), Identity::generate());
    arrive(&mut pl, &a, &link);
    arrive(&mut pl, &b, &link);
    assert!(pl.confirm_single_use().unwrap().is_empty());
    assert!(!pl.spent_by_other(&link, &a.user()));
    assert_eq!(pl.acl().role(&b.user()), Some(Role::Reader));
}

#[test]
fn a_single_use_link_is_spent_for_everyone_else_only() {
    let (_, mut pl) = owned();
    let link = pl.invite(Role::Editor, HOUR_MS, true).unwrap();
    let (bob, carol) = (Identity::generate(), Identity::generate());
    assert!(!pl.spent_by_other(&link, &carol.user()));
    arrive(&mut pl, &bob, &link);
    assert!(pl.spent_by_other(&link, &carol.user()));
    assert!(!pl.spent_by_other(&link, &bob.user()), "Bob may retry");
    let other_link = pl.invite(Role::Editor, HOUR_MS, true).unwrap();
    assert!(!pl.spent_by_other(&other_link, &carol.user()));
}

#[test]
fn a_removed_member_gets_a_proof_others_do_not() {
    let (_, mut pl) = owned();
    let link = pl.invite(Role::Editor, HOUR_MS, false).unwrap();
    let (bob, stranger) = (Identity::generate(), Identity::generate());
    let join = arrive(&mut pl, &bob, &link);
    assert!(!pl.is_removed(&bob.user()));
    assert!(pl.removal_proof(&bob.user()).is_empty());

    let genesis: Vec<AclEntry> = pl.acl_entries().cloned().collect();
    pl.set_role(bob.user(), None).unwrap();
    assert!(pl.is_removed(&bob.user()));
    assert!(!pl.is_removed(&stranger.user()), "never a member");
    assert!(pl.removal_proof(&stranger.user()).is_empty());

    // Bob's own copy learns it from the proof alone.
    let mut bobs = SharedPlaylist::from_parts(*pl.id(), bob.clone(), genesis, []).unwrap();
    bobs.ingest_acl([join]).unwrap();
    assert_eq!(bobs.my_role(), Some(Role::Editor));
    bobs.ingest_acl(pl.removal_proof(&bob.user())).unwrap();
    assert_eq!(bobs.my_role(), None);
    assert!(bobs.push_track(&track("late")).is_err());
}

#[test]
fn a_demotion_is_not_a_removal() {
    let (_, mut pl) = owned();
    let link = pl.invite(Role::Editor, HOUR_MS, false).unwrap();
    let bob = Identity::generate();
    arrive(&mut pl, &bob, &link);
    pl.set_role(bob.user(), Some(Role::Reader)).unwrap();
    assert!(!pl.is_removed(&bob.user()));
    assert!(pl.removal_proof(&bob.user()).is_empty());
}

#[test]
fn members_cannot_use_owner_powers() {
    let (_, mut pl) = owned();
    let link = pl.invite(Role::Editor, HOUR_MS, false).unwrap();
    let bob = Identity::generate();
    arrive(&mut pl, &bob, &link);
    let entries: Vec<AclEntry> = pl.acl_entries().cloned().collect();
    let owner = pl.acl().owner();
    let mut bobs = SharedPlaylist::from_parts(*pl.id(), bob, entries, []).unwrap();
    assert!(bobs.invite(Role::Reader, HOUR_MS, false).is_err());
    assert!(bobs.set_role(owner, None).is_err());
    assert!(bobs.transfer(owner).is_err());
    assert!(bobs.revoke_links().is_err());
}

#[test]
fn the_owner_role_cannot_be_given_away() {
    let (_, mut pl) = owned();
    let stranger = Identity::generate().user();
    assert!(pl.invite(Role::Owner, HOUR_MS, false).is_err());
    assert!(pl.set_role(stranger, Some(Role::Owner)).is_err());
    assert!(pl.transfer(stranger).is_err(), "not a member");
}

#[test]
fn editing_positions_are_checked() {
    let (_, mut pl) = owned();
    assert!(pl.insert_track(1, &track("a")).is_err());
    assert!(pl.remove_track(0).is_err());
    pl.push_track(&track("a")).unwrap();
    pl.push_track(&track("b")).unwrap();
    assert!(pl.move_track(0, 2).is_err());
    pl.move_track(0, 1).unwrap();
    let ids: Vec<String> = pl.tracks().into_iter().map(|t| t.track.id).collect();
    assert_eq!(ids, ["b", "a"]);
}

#[test]
fn duplicates_follow_the_setting() {
    let (_, mut pl) = owned();
    pl.push_track(&track("a")).unwrap();
    assert!(pl.check_add(&[track("a")]).is_err());
    assert!(pl.check_add(&[track("b")]).is_ok());
    pl.set_settings(&PlaylistSettings { allow_duplicates: true, ..pl.settings() })
        .unwrap();
    assert!(pl.check_add(&[track("a")]).is_ok());
}

#[test]
fn settings_survive_a_round_trip() {
    let (_, mut pl) = owned();
    let wanted = PlaylistSettings {
        visibility: Visibility::Friends,
        color: Some(0x00ff_8800),
        cover: Some(vec![1, 2, 3]),
        editors_can_add: false,
        allow_duplicates: true,
    };
    pl.set_settings(&wanted).unwrap();
    assert_eq!(pl.settings(), wanted);
}
