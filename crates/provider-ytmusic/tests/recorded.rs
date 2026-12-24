//! Replays real YouTube Music responses, recorded on your machine, to tell quickly when the
//! service changes its format.
//!
//! Record (network, signed out, a few seconds):
//! `cargo test -p mixtape-provider-ytmusic --test recorded record -- --ignored --nocapture`
//!
//! The files go to `tests/fixtures/recorded/`. The other tests replay them offline; with no
//! recording they check nothing and say so. Commit the files to compare a new recording with
//! the previous one.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use std::path::PathBuf;

use mixtape_provider_ytmusic::{Song, YtMusic, parse};
use serde_json::{Value, json};

const QUERY: &str = "Daft Punk Get Lucky";
/// "Songs" filter of the search, as the provider sends it.
const SONGS_FILTER: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";
/// Fields that identify the visitor or the request: never written to disk.
const PRIVATE: [&str; 5] = [
    "responseContext",
    "trackingParams",
    "clickTrackingParams",
    "visitorData",
    "loggingContext",
];

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/recorded")
}

fn scrub(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, _| !PRIVATE.contains(&key.as_str()));
            map.values_mut().for_each(scrub);
        }
        Value::Array(list) => list.iter_mut().for_each(scrub),
        _ => {}
    }
}

/// The recording of that name, or `None` (with a note) if it was never made.
fn recorded(name: &str) -> Option<Value> {
    let path = folder().join(format!("{name}.json"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("not recorded, nothing checked: {}", path.display());
        return None;
    };
    Some(serde_json::from_str(&text).expect("the recording is not valid JSON"))
}

fn check_songs(songs: &[Song]) {
    assert!(songs.len() >= 5, "only {} tracks read", songs.len());
    for s in songs {
        assert!(!s.video_id.is_empty() && !s.title.is_empty(), "incomplete track: {s:?}");
    }
    let complete = songs.iter().filter(|s| !s.artists.is_empty() && s.duration_ms.is_some());
    assert!(complete.count() * 5 >= songs.len() * 4, "artists or durations are no longer read");
}

fn check_search(response: &Value) {
    check_songs(&parse::songs(response));
}

fn check_search_all(response: &Value) {
    assert!(!parse::albums(response).is_empty(), "no album read");
    assert!(!parse::artists(response).is_empty(), "no artist read");
}

fn check_radio(response: &Value) {
    check_songs(&parse::queue(response));
}

fn check_home(response: &Value) {
    let shelves = parse::home(response);
    assert!(!shelves.is_empty(), "no home row read");
    assert!(shelves.iter().all(|s| !s.title.is_empty()));
}

/// The signed-out home has a second page: its token must still be found.
fn check_home_first(response: &Value) {
    check_home(response);
    assert!(parse::home_continuation(response).is_some(), "no next page read");
}

#[test]
#[ignore]
fn record() {
    let yt = YtMusic::new(None);
    std::fs::create_dir_all(folder()).unwrap();
    let save = |name: &str, mut response: Value| {
        scrub(&mut response);
        let text = serde_json::to_string_pretty(&response).unwrap();
        std::fs::write(folder().join(format!("{name}.json")), text).unwrap();
        println!("recorded {name}");
        response
    };
    let call = |method: &str, body: Value| yt.debug_call(method, body).expect("call refused");

    let search =
        save("search_songs", call("search", json!({ "query": QUERY, "params": SONGS_FILTER })));
    let all = save("search_all", call("search", json!({ "query": QUERY })));
    let id = parse::songs(&search)
        .first()
        .expect("no track read in the search")
        .video_id
        .clone();
    let radio = save(
        "radio",
        call(
            "next",
            json!({
                "videoId": id,
                "playlistId": format!("RDAMVM{id}"),
                "params": "wAEB",
                "isAudioOnly": true,
                "enablePersistentPlaylistPanel": true,
            }),
        ),
    );
    let home = save("home", call("browse", json!({ "browseId": "FEmusic_home" })));
    let more = parse::home_continuation(&home)
        .map(|token| save("home_more", call("browse", json!({ "continuation": token }))));

    // Everything is written before checking, so a failure leaves the files to look at.
    check_search(&search);
    check_search_all(&all);
    check_radio(&radio);
    check_home_first(&home);
    if let Some(more) = more {
        check_home(&more);
    }
}

#[test]
fn recorded_search() {
    if let Some(r) = recorded("search_songs") {
        check_search(&r);
    }
    if let Some(r) = recorded("search_all") {
        check_search_all(&r);
    }
}

#[test]
fn recorded_radio() {
    if let Some(r) = recorded("radio") {
        check_radio(&r);
    }
}

#[test]
fn recorded_home() {
    if let Some(r) = recorded("home") {
        check_home_first(&r);
    }
    if let Some(r) = recorded("home_more") {
        check_home(&r);
    }
}

#[test]
fn private_fields_are_removed_at_any_depth() {
    let mut value = json!({
        "responseContext": { "visitorData": "secret" },
        "contents": [{ "title": "kept", "trackingParams": "x", "run": { "visitorData": "y" } }],
    });
    scrub(&mut value);
    assert_eq!(value, json!({ "contents": [{ "title": "kept", "run": {} }] }));
}
