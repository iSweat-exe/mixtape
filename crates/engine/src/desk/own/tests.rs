#![allow(clippy::unwrap_used, clippy::expect_used)]

use mixtape_core::ProviderId;
use mixtape_userdata::history::Listen;

use super::super::tests::state;
use super::*;

fn track(id: &str) -> TrackRef {
    let mut track = TrackRef::new(ProviderId::YtMusic, id);
    track.title = Some(id.to_uppercase());
    track
}

fn listen(
    id: &str,
    at: u64,
) -> Listen {
    Listen::new(track(id), id.to_uppercase(), "Ana".into(), at, 100_000)
}

/// A device that liked these, the last first.
fn device(likes: &[&str]) -> State {
    let mut state = state();
    state.likes.replace(likes.iter().map(|id| track(id)).collect()).unwrap();
    state.observe();
    state
}

fn like(
    state: &mut State,
    id: &str,
) {
    let liked = state.likes.toggle(track(id)).unwrap();
    state.changed_like(&track(id), liked);
}

/// One exchange, as the network makes it. Returns how many items travelled.
fn exchange(
    a: &mut State,
    b: &mut State,
) -> usize {
    let (of_a, of_b) = (a.ledger(), b.ledger());
    let buckets = of_a.differing(&of_b.digests());
    let to_a = of_b.missing(&buckets, &of_a.have(&buckets));
    let to_b = of_a.missing(&buckets, &of_b.have(&buckets));
    let sent = to_a.len() + to_b.len();
    a.take_in(to_a).unwrap();
    b.take_in(to_b).unwrap();
    sent
}

fn likes(state: &State) -> Vec<&str> {
    state.likes.tracks().iter().map(|t| t.id.as_str()).collect()
}

#[test]
fn likes_are_joined_and_an_unlike_travels() {
    let (mut computer, mut phone) = (device(&["b", "a"]), device(&["c"]));
    exchange(&mut computer, &mut phone);
    assert_eq!(likes(&computer).len(), 3);
    assert_eq!(likes(&computer), likes(&phone));
    like(&mut phone, "a");
    like(&mut computer, "d");
    assert!(phone.to_send && computer.to_send);
    exchange(&mut computer, &mut phone);
    assert_eq!(likes(&computer)[0], "d", "the last liked comes first");
    assert!(!likes(&computer).contains(&"a"));
    assert_eq!(likes(&computer), likes(&phone));
    assert_eq!(exchange(&mut computer, &mut phone), 0, "nothing more to say");
}

#[test]
fn a_lost_list_does_not_empty_the_other_device() {
    let (mut computer, mut phone) = (device(&["b", "a"]), device(&[]));
    exchange(&mut computer, &mut phone);
    // The file of the phone could not be read.
    phone.likes.replace(Vec::new()).unwrap();
    phone.observe();
    exchange(&mut computer, &mut phone);
    assert_eq!(likes(&computer), ["b", "a"]);
}

#[test]
fn files_of_a_device_stay_on_it() {
    let mut computer = device(&["a"]);
    let file = TrackRef::new(ProviderId::Local, "C:/song.mp3");
    computer.likes.toggle(file.clone()).unwrap();
    computer.changed_like(&file, true);
    computer
        .history
        .record(Listen::new(file, "Song".into(), "Me".into(), 5, 1))
        .unwrap();
    let mut phone = device(&["b"]);
    exchange(&mut computer, &mut phone);
    assert_eq!(phone.likes.tracks().len(), 2);
    assert!(phone.history.is_empty());
    assert_eq!(likes(&computer)[0], "C:/song.mp3", "and keeps its place there");
}

#[test]
fn history_is_joined_in_order_and_erased_everywhere() {
    let (mut computer, mut phone) = (device(&[]), device(&[]));
    computer.history.record(listen("a", 100)).unwrap();
    computer.history.record(listen("c", 300)).unwrap();
    phone.history.record(listen("b", 200)).unwrap();
    phone.history.record(listen("c", 300)).unwrap();
    exchange(&mut computer, &mut phone);
    let at = |s: &State| s.history.recent().map(|l| l.at).collect::<Vec<_>>();
    assert_eq!(at(&computer), [300, 200, 100], "the listen both had is there once");
    assert_eq!(at(&phone), at(&computer));
    assert_eq!(exchange(&mut computer, &mut phone), 0);

    phone.history.clear().unwrap();
    phone.cleared_history();
    exchange(&mut computer, &mut phone);
    assert!(computer.history.is_empty() && phone.history.is_empty());
}

#[test]
fn what_was_erased_before_pairing_leaves_the_new_device_its_own_listens() {
    let mut computer = device(&[]);
    computer.cleared_history();
    let mut phone = device(&[]);
    phone.history.record(listen("mine", 100)).unwrap();
    phone.own.start_over(now_ms() / 1000 + 60);
    exchange(&mut computer, &mut phone);
    assert_eq!(phone.history.len(), 1);
    assert!(computer.history.is_empty());
    assert_eq!(exchange(&mut computer, &mut phone), 0, "it is not offered again and again");
}

#[test]
fn the_furthest_heard_last_wins_for_an_episode() {
    let (mut computer, mut phone) = (device(&[]), device(&[]));
    let hour = Some(3_600_000);
    computer.episodes.saw([&track("e")]).unwrap();
    computer.episodes.heard(&track("e"), 600_000, hour, 1_000);
    exchange(&mut computer, &mut phone);
    let minutes = |s: &State| s.episodes.resume_point(&track("e")).unwrap().as_secs() / 60;
    assert_eq!(minutes(&phone), 10);
    // Heard again on the phone, which was never told that it is an episode.
    phone.episodes.heard(&track("e"), 300_000, hour, 2_000);
    exchange(&mut computer, &mut phone);
    assert_eq!(minutes(&computer), 5);
}

#[test]
fn a_setting_travels_alone_and_what_belongs_to_a_device_does_not() {
    // `save` writes the profile's file: only the items are looked at here.
    let mut computer = device(&[]);
    let before = computer.settings.clone();
    computer.settings.audio.normalize = true;
    computer.settings.audio.output = Some("Speakers".into());
    computer.settings.lastfm.api_key = "key".into();
    computer.settings.soundcloud.client_id = "id".into();
    computer.settings.network.offline = true;
    computer.changed_settings(&before);
    let ledger = computer.ledger();
    let sent: Vec<&str> = ledger.under(SETTING).map(|(key, _)| key).collect();
    assert_eq!(sent, ["setting/audio.normalize"]);

    let mine = Settings::default();
    let next = with_setting(&mine, "setting/audio.normalize", "true").unwrap();
    assert!(next.audio.normalize);
    assert!(with_setting(&mine, "setting/audio.normalize", "\"yes\"").is_none());
    assert!(with_setting(&mine, "setting/audio.of_the_future", "1").is_none());
    assert!(with_setting(&mine, "setting/audio.output", "\"Speakers\"").is_none());
    assert!(with_setting(&mine, "setting/lastfm.enabled", "true").is_none());
}

#[test]
fn an_item_of_a_newer_version_is_kept_and_passed_on() {
    let mut old = device(&[]);
    let item = Item { stamp: 5, value: Some("1".into()) };
    old.take_in(Items::from([("setting/audio.of_the_future".to_owned(), item.clone())]))
        .unwrap();
    assert_eq!(old.ledger().get("setting/audio.of_the_future"), Some(&item));
}
