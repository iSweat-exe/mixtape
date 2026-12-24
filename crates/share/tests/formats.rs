//! What travels between devices or stays on disk: identifiers, links, signatures, files.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mixtape_core::{ProviderId, TrackRef};
use mixtape_share::playlist::SharedPlaylist;
use mixtape_share::social::{Compat, ListenRecord, PROTOCOL_VERSION, SocialLog};
use mixtape_share::{
    DeviceCert, GuestRights, Identity, Invite, ListenInvite, MemoryKeyStore, PlaylistId, Role,
    SessionId, Store, codec,
};

fn owned() -> (Identity, SharedPlaylist) {
    let me = Identity::generate();
    let (pl, _, _) = SharedPlaylist::create(me.clone(), "Mine", None).unwrap();
    (me, pl)
}

#[test]
fn keys_are_created_once_then_reused() {
    let store = MemoryKeyStore::default();
    let first = Identity::load_or_create(&store).unwrap();
    let again = Identity::load_or_create(&store).unwrap();
    assert_eq!(first.user(), again.user());
    assert_eq!(first.device(), again.device());
    assert_ne!(first.user(), first.device());
}

#[test]
fn a_device_certificate_cannot_be_moved_to_another_device() {
    let (a, b) = (Identity::generate(), Identity::generate());
    a.cert().verify().unwrap();
    let forged = DeviceCert { device: b.device(), ..a.cert().clone() };
    assert!(forged.verify().is_err());
}

#[test]
fn unreadable_identifiers_are_refused() {
    let owner = Identity::generate().user();
    for bad in ["", "abc", "abc.def", &format!("{}.zz", owner.to_z32())] {
        assert!(bad.parse::<PlaylistId>().is_err(), "{bad:?}");
    }
    let short = format!("{}.0011", owner.to_z32());
    assert!(short.parse::<PlaylistId>().is_err());
    assert!("zz".parse::<SessionId>().is_err());
    assert!("0011".parse::<SessionId>().is_err());
    let session = SessionId::random();
    assert_eq!(session.to_string().parse::<SessionId>().unwrap(), session);
}

#[test]
fn a_signed_update_cannot_be_altered_or_replayed_elsewhere() {
    let (_, mut pl) = owned();
    let update = pl.set_title("Other").unwrap();
    let id = *pl.id();
    update.verify(&id).unwrap();
    assert!(update.verify(&PlaylistId::new(Identity::generate().user())).is_err());

    let mut tampered = update.clone();
    tampered.at_ms += 1;
    assert!(tampered.verify(&id).is_err());
    let mut tampered = update.clone();
    tampered.end += 1;
    assert!(tampered.verify(&id).is_err());
    let mut tampered = update;
    tampered.payload.push(0);
    assert!(tampered.verify(&id).is_err());
}

#[test]
fn a_playlist_link_cut_anywhere_is_refused_without_panicking() {
    let (me, pl) = owned();
    let invite = Invite {
        playlist: *pl.id(),
        title: "Été".into(),
        inviter: Some("Inès".into()),
        track_count: 2,
        host: serde_json::from_value(serde_json::json!({ "id": me.device(), "addrs": [] }))
            .unwrap(),
        capability: pl.invite(Role::Editor, 1_000, true).unwrap(),
    };
    let link = invite.to_link();
    assert_eq!(Invite::parse(&link).unwrap(), invite);
    for end in 0..link.len() {
        if let Some(cut) = link.get(..end) {
            assert!(Invite::parse(cut).is_err(), "{end} characters");
        }
    }
}

#[test]
fn a_listen_link_is_not_a_playlist_link() {
    let (_, pl) = owned();
    assert!(ListenInvite::parse(&format!("mixtape://join/{}", pl.id())).is_err());
    assert!(ListenInvite::parse("mixtape://listen/2AAAA").is_err());
    assert!(ListenInvite::parse("").is_err());
}

#[test]
fn signatures_are_bound_to_their_message_type() {
    let body = ("same", 1);
    assert_ne!(codec::signing_bytes("acl", &body), codec::signing_bytes("listen", &body));
    assert_eq!(codec::hex(&[0x0a, 0xff]), "0aff");
    assert_ne!(codec::random::<16>(), codec::random::<16>());
}

#[test]
fn guest_rights_never_exceed_the_session() {
    let some = GuestRights { pause: true, skip: false, add: true };
    assert_eq!(some.min(GuestRights::ALL), some);
    assert_eq!(GuestRights::ALL.min(GuestRights::HOST_ONLY), GuestRights::HOST_ONLY);
    assert_eq!(some.min(GuestRights::default()), GuestRights::default());
}

#[test]
fn protocol_versions_are_compared() {
    assert_eq!(Compat::of(PROTOCOL_VERSION), Compat::Compatible);
    assert_eq!(Compat::of(PROTOCOL_VERSION - 1), Compat::PeerOlder);
    assert_eq!(Compat::of(PROTOCOL_VERSION + 1), Compat::PeerNewer);
    assert!(!Compat::Compatible.is_mismatch());
}

#[test]
fn playlists_and_the_social_log_come_back_from_disk() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let (me, mut pl) = owned();
    let mut t = TrackRef::new(ProviderId::YtMusic, "v");
    t.title = Some("Kept".into());
    pl.push_track(&t).unwrap();
    store.save(&pl, &[]).unwrap();
    store
        .save_social(&SocialLog {
            listens: vec![ListenRecord {
                title: "Drive".into(),
                users: vec![me.user()],
                started_ms: 1,
                minutes: 3,
                playlist: Some(*pl.id()),
            }],
            ..SocialLog::default()
        })
        .unwrap();

    let (loaded, bad) = store.load_all(&me);
    assert!(bad.is_empty());
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].0.tracks(), pl.tracks());
    assert_eq!(store.load_social().listens.len(), 1);

    store.remove(pl.id()).unwrap();
    store.remove(pl.id()).unwrap();
    assert!(store.load_all(&me).0.is_empty());
}
