//! Shared playlists, listening together, and pairing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use serde_json::{Value, json};
use tauri::Listener;

use super::{bench, call, track};

#[test]
fn a_playlist_is_made_changed_and_left() {
    let bench = bench();
    let id = bench.ok("create_playlist", json!({ "title": "Mix" }));
    let get = || bench.ok("playlist", json!({ "id": id }));
    for name in ["a", "b"] {
        bench.ok("add_to_playlist", json!({ "id": id, "track": track(name) }));
    }
    bench.ok("move_in_playlist", json!({ "id": id, "from": 1, "to": 0 }));
    bench.ok("remove_from_playlist", json!({ "id": id, "index": 1 }));
    bench.ok("rename_playlist", json!({ "id": id, "title": "Tape", "description": "Side A" }));
    let playlist = get();
    assert_eq!(playlist["title"], "Tape");
    assert_eq!(playlist["tracks"].as_array().unwrap().len(), 1);
    assert_eq!(playlist["tracks"][0]["id"], "b");

    bench.ok("set_playlist_visibility", json!({ "id": id, "visibility": "link" }));
    bench.refused("set_playlist_visibility", json!({ "id": id, "visibility": "everyone" }));
    bench.ok("set_playlist_cover", json!({ "id": id, "picture": null }));
    bench.refused("set_role", json!({ "id": id, "user": "nobody", "role": "editor" }));
    let link = bench.ok("invite", json!({ "id": id, "role": "editor" }));
    assert!(!link.as_str().unwrap().is_empty());
    bench.refused("join", json!({ "link": "nowhere" }));

    let changes = bench.ok("playlist_activity", json!({ "id": id }));
    assert!(!changes.as_array().unwrap().is_empty());
    bench.refused("undo_activity", json!({ "id": id, "activity": "unknown" }));
    assert!(bench.ok("recent_additions", json!({})).is_array());

    bench.ok("leave_playlist", json!({ "id": id }));
    let left = bench.ok("playlists", json!({}))["items"].clone();
    assert!(left.as_array().unwrap().iter().all(|p| p["id"] != id));
    bench.refused("playlist", json!({ "id": "not an identifier" }));
}

#[test]
fn alone_there_is_nobody_to_share_with() {
    let bench = bench();
    for command in ["playlist_offers", "peers", "own_devices"] {
        assert_eq!(bench.ok(command, json!({})), json!([]), "{command}");
    }
    assert_eq!(bench.ok("sync_own_devices", json!({})), 0);
    assert!(!bench.ok("diagnostics", json!({})).as_array().unwrap().is_empty());
    bench.refused("accept_offer", json!({ "id": "x" }));
    bench.refused("decline_offer", json!({ "id": "x" }));
}

#[test]
fn network_settings_are_checked_then_applied() {
    let bench = bench();
    bench.refused("apply_network", json!({ "relays": "ht!tp", "dns": "none", "pseudo": "" }));
    bench.ok("apply_network", json!({ "relays": "none", "dns": "none", "pseudo": " Lea " }));
    let settings = bench.ok("settings", json!({}))["settings"].clone();
    assert_eq!(settings["network"]["pseudo"], "Lea");
    assert_eq!(settings["network"]["offline"], true, "still offline");
    assert_eq!(bench.ok("playlists", json!({}))["state"], "ready");
}

#[test]
fn a_session_is_hosted_then_closed() {
    let bench = bench();
    let told = Arc::new(AtomicBool::new(false));
    let heard = told.clone();
    bench.window.listen_any("listen", move |_| heard.store(true, Ordering::SeqCst));

    let session = json!({ "title": "Evening", "sharedControl": true, "friends": [] });
    bench.ok("listen_start", session);
    let state = bench.ok("listen_state", json!({}));
    assert_eq!(state["session"]["title"], "Evening");
    assert!(!bench.ok("listen_link", json!({})).as_str().unwrap().is_empty());
    bench.until("the interface to be told", |_| told.load(Ordering::SeqCst));
    bench.ok("listen_set_shared", json!({ "sharedControl": false }));
    bench.ok("listen_group_radio", json!({ "on": true }));
    assert_eq!(bench.ok("listen_state", json!({}))["group_radio"], true);
    bench.ok("listen_group_radio", json!({ "on": false }));
    bench.refused("listen_transfer", json!({ "user": "nobody" }));
    bench.refused("listen_join", json!({ "link": "nowhere" }));
    bench.refused("listen_accept", json!({ "session": "unknown" }));
    bench.ok("listen_decline", json!({ "session": "unknown" }));
    // Whether a vote counts is the engine's business: it must only be passed on.
    let _ = call(&bench.window, "listen_vote", json!({ "key": "unknown" }));
    bench.ok("listen_leave", json!({}));
    assert_eq!(bench.ok("listen_state", json!({}))["session"], Value::Null);
}

#[test]
fn a_profile_goes_from_the_code_to_the_device_that_read_it() {
    let bench = bench();
    assert_eq!(bench.ok("pairing_state", json!({}))["state"], "closed");
    bench.ok("pairing_answer", json!({ "accept": true }));
    bench.refused("pairing_receive", json!({ "link": "nowhere" }));

    bench.ok("toggle_like", json!({ "track": track("kept") }));
    let code = bench.ok("pairing_start", json!({}));
    assert!(code["image"].as_str().unwrap().contains("<svg"));
    assert_eq!(bench.ok("pairing_state", json!({}))["state"], "waiting");

    // Both sides are this application: it sends its profile to itself.
    let window = bench.window.clone();
    let link = code["link"].clone();
    let phone = thread::spawn(move || call(&window, "pairing_receive", json!({ "link": link })));
    bench.until("the question", |b| b.ok("pairing_state", json!({}))["state"] == "asking");
    bench.ok("pairing_answer", json!({ "accept": true }));
    assert_eq!(phone.join().unwrap(), Ok(Value::Null));
    assert_eq!(bench.ok("likes", json!({}))[0]["id"], "kept");
    bench.ok("toggle_like", json!({ "track": track("kept") }));
    bench.ok("pairing_stop", json!({}));
    assert_eq!(bench.ok("pairing_state", json!({}))["state"], "closed");
}
