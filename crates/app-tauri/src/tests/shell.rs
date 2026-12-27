//! The windows, the system and what reaches outside them.

use serde_json::{Value, json};
use tauri::Manager;

use super::{bench, track};

#[test]
fn the_mini_player_opens_grows_and_closes() {
    let bench = bench();
    bench.ok("toggle_mini", json!({}));
    assert!(bench.window.get_webview_window("mini").is_some());
    bench.ok("resize_mini", json!({ "extended": true }));
    bench.ok("resize_mini", json!({ "extended": false }));
    bench.ok("show_main", json!({}));
}

#[test]
fn only_pages_of_the_project_are_opened() {
    let bench = bench();
    let refused = bench.refused("open_release", json!({ "url": "https://example.org/" }));
    assert_eq!(refused, "not a page of the project");
    assert_eq!(bench.refused("install_update", json!({})), "no update was downloaded");
}

#[test]
fn system_controls_can_all_be_off() {
    let bench = bench();
    let wanted = json!({ "media_keys": false, "tray_icon": false, "global_shortcuts": false });
    let labels = json!({
        "show": "Show", "playPause": "Play", "next": "Next", "previous": "Previous", "quit": "Quit",
    });
    let failures = bench.ok("apply_system", json!({ "wanted": wanted, "labels": labels }));
    let none = json!({ "mediaKeys": null, "trayIcon": null, "globalShortcuts": null });
    assert_eq!(failures, none);
}

#[test]
fn discord_is_previewed_without_being_told() {
    let bench = bench();
    let listening = |provider: &str| {
        let mut track = track("dQw4w9WgXcQ");
        track["provider"] = json!(provider);
        json!({
            "track": track, "service": "Service", "playing": true,
            "positionMs": 1_000, "durationMs": 60_000,
        })
    };
    let settings = bench.ok("settings", json!({}))["settings"]["discord"].clone();
    let preview = |listening: Value| {
        let texts = json!({ "hiddenTitle": "Music", "paused": "Paused", "button": "Listen" });
        let asked = json!({
            "listening": listening, "texts": texts, "settings": settings, "preview": true,
        });
        bench.ok("discord_presence", asked)
    };
    for provider in ["ytmusic", "spotify", "deezer", "soundcloud"] {
        assert_eq!(preview(listening(provider))["details"], "dQw4w9WgXcQ", "{provider}");
    }
    assert_eq!(preview(listening("tape")), Value::Null);
    assert_eq!(preview(Value::Null), Value::Null);
    assert!(bench.ok("discord_available", json!({})).is_boolean());
}
