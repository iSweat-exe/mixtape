//! The queue and the player.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mixtape_engine::Ask;
use serde_json::{Value, json};
use tauri::Listener;

use super::{Bench, bench, text};

fn queue(bench: &Bench) -> Vec<String> {
    let state = bench.ok("snapshot", json!({}));
    let titles = state["queue"].as_array().unwrap().iter();
    titles.map(|t| t["title"].as_str().unwrap().to_owned()).collect()
}

fn empty(bench: &Bench) {
    for _ in queue(bench) {
        bench.ok("remove", json!({ "index": 0 }));
    }
}

/// Three files of silence, alone in the queue.
fn three(bench: &Bench) -> Vec<Value> {
    empty(bench);
    let files: Vec<_> = ["one.wav", "two.wav", "three.wav"]
        .iter()
        .map(|name| text(&bench.silence(name)))
        .collect();
    let tracks = bench.ok("local_files", json!({ "paths": files }));
    let tracks = tracks.as_array().unwrap().clone();
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[0]["durationMs"], 60_000);
    bench.ok("play_list", json!({ "tracks": tracks, "index": 0 }));
    tracks
}

#[test]
fn the_queue_follows_what_is_asked() {
    let bench = bench();
    let tracks = three(&bench);
    assert_eq!(queue(&bench), ["one", "two", "three"]);

    bench.ok("move_track", json!({ "from": 2, "to": 1 }));
    assert_eq!(queue(&bench), ["one", "three", "two"]);
    bench.ok("remove", json!({ "index": 1 }));
    assert_eq!(queue(&bench), ["one", "two"]);
    bench.ok("play_next", json!({ "track": tracks[2] }));
    bench.ok("enqueue", json!({ "track": tracks[2] }));
    // Added after what was asked for, before the rest of the list.
    assert_eq!(queue(&bench), ["one", "three", "three", "two"]);

    bench.ok("jump", json!({ "index": 2 }));
    assert_eq!(bench.ok("snapshot", json!({}))["current"], 2);
    bench.ok("skip_previous", json!({}));
    bench.ok("skip_next", json!({}));
    bench.ok("jump", json!({ "index": 0 }));
    bench.ok("clear_upcoming", json!({}));
    assert_eq!(queue(&bench), ["one"]);
}

#[test]
fn a_track_of_an_unknown_service_is_left_out() {
    let bench = bench();
    let tracks = three(&bench);
    let unknown = json!({ "provider": "tape", "id": "x", "title": "x", "artist": "y" });
    let list = json!([unknown, tracks[0], tracks[1]]);
    empty(&bench);
    bench.ok("play_list", json!({ "tracks": list, "index": 2 }));
    assert_eq!(queue(&bench), ["one", "two"]);
    assert_eq!(bench.ok("snapshot", json!({}))["current"], 1, "the one that was picked");
    bench.ok("enqueue", json!({ "track": unknown }));
    bench.ok("play_next", json!({ "track": unknown }));
    assert_eq!(queue(&bench).len(), 2);
}

#[test]
fn the_player_keeps_its_settings() {
    let bench = bench();
    three(&bench);
    bench.ok("set_volume", json!({ "volume": 0.5 }));
    let before = bench.ok("snapshot", json!({}));
    assert_eq!(before["volume"], 0.5);
    bench.ok("toggle_shuffle", json!({}));
    bench.ok("cycle_repeat", json!({}));
    let after = bench.ok("snapshot", json!({}));
    assert_ne!(after["shuffle"], before["shuffle"]);
    assert_ne!(after["repeat"], before["repeat"]);
    // As the other tests expect it.
    bench.ok("toggle_shuffle", json!({}));
    while bench.ok("snapshot", json!({}))["repeat"] != before["repeat"] {
        bench.ok("cycle_repeat", json!({}));
    }
    bench.ok("seek", json!({ "ms": 1_000 }));
    bench.ok("toggle", json!({}));
    bench.ok("choose", json!({ "index": null }));
    assert_eq!(bench.ok("spectrum", json!({})).as_array().unwrap().len(), 32);

    let running = bench.running();
    for ask in [Ask::Play, Ask::Play, Ask::Pause, Ask::Pause] {
        running.control(ask);
    }
    assert!(!running.session.snapshot().playing);
    let wanted = running.session.snapshot().queue[1].to_ref().unwrap();
    running.control(Ask::Add(wanted.clone()));
    assert_eq!(queue(&bench).len(), 4);
    running.control(Ask::Pick(wanted));
    let state = running.session.snapshot();
    assert_eq!(state.queue[state.current.unwrap()].title, "two");
}

#[test]
fn each_change_is_told_to_the_interface() {
    let bench = bench();
    let heard = Arc::new(AtomicBool::new(false));
    let told = heard.clone();
    bench.window.listen_any("state", move |_| told.store(true, Ordering::SeqCst));
    three(&bench);
    bench.until("the state", |_| heard.load(Ordering::SeqCst));
}

#[test]
fn dropped_files_are_sorted_by_what_they_hold() {
    let bench = bench();
    let song = bench.silence("dropped.wav");
    let list =
        "#EXTM3U\n#EXTINF:60,Artist - Title\nhttps://music.youtube.com/watch?v=dQw4w9WgXcQ\n";
    let list = bench.file("Road.m3u8", list.as_bytes());
    let export = r#"{"playlists":[{"name":"Dropped","items":[{"track":{"trackName":"A",
        "artistName":"B","albumName":"C","trackUri":"spotify:track:a"}}]}]}"#;
    let export = bench.file("Playlist1.json", export.as_bytes());

    let paths = [text(&song), text(&list), text(&export)];
    let dropped = bench.ok("open_dropped", json!({ "paths": paths }));
    assert_eq!(dropped["tracks"][0]["title"], "dropped");
    assert_eq!(dropped["imported"], true);
    let made = bench.ok("playlist", json!({ "id": dropped["playlist"] }));
    assert_eq!(made["title"], "Road");
    bench.ok("import_reset", json!({}));

    let missing = text(&bench.folder.join("missing.m3u"));
    bench.refused("open_dropped", json!({ "paths": [missing] }));
}
