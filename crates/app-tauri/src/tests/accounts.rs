//! Accounts of the music services, and what is imported from them.

use serde_json::{Value, json};

use super::{bench, track};

#[test]
fn a_youtube_session_is_kept_then_forgotten() {
    let bench = bench();
    bench.refused("youtube_cookies", json!({ "header": "theme=dark" }));
    let header = "SAPISID=a; __Secure-3PAPISID=b; __Secure-1PSID=c; SID=d; HSID=e; SSID=f; \
                  APISID=g; LOGIN_INFO=h";
    bench.ok("youtube_cookies", json!({ "header": header }));
    assert_eq!(bench.ok("settings", json!({}))["signed_in"], true);
    bench.ok("sign_out", json!({}));
    assert_eq!(bench.ok("settings", json!({}))["signed_in"], false);
}

#[test]
fn spotify_needs_an_account() {
    let bench = bench();
    let status = bench.ok("spotify_status", json!({}));
    assert_eq!(status["signedIn"], false);
    assert_eq!(bench.ok("spotify_library", json!({}))["playlists"], json!([]));
    bench.refused("spotify_playlist", json!({ "id": "x" }));
    let nameless = json!({ "mode": "official", "clientId": " " });
    bench.refused("spotify_sign_in", nameless.clone());
    // The one before is no longer waited for.
    bench.refused("spotify_sign_in", nameless);
    bench.ok("spotify_cancel_sign_in", json!({}));
    bench.ok("spotify_sign_out", json!({}));
}

#[test]
fn soundcloud_can_be_turned_off() {
    let bench = bench();
    let mut account = bench.ok("settings", json!({}))["settings"]["soundcloud"].clone();
    account["mode"] = json!("off");
    let found = bench.ok("set_soundcloud", json!({ "account": account, "secret": "typed" }));
    assert_eq!(found, Value::Null);
}

#[test]
fn lastfm_asks_for_every_field_and_forgets_the_account() {
    let bench = bench();
    let status = bench.ok("lastfm_status", json!({}));
    assert_eq!(status["connected"], false);
    let blank = json!({ "apiKey": "key", "sharedSecret": "", "username": "zoe", "password": "p" });
    assert_eq!(bench.refused("lastfm_connect", blank), "fill in every field");
    bench.ok("lastfm_disconnect", json!({}));
}

#[test]
fn a_connected_lastfm_account_is_used_until_it_is_removed() {
    use mixtape_core::{ProviderId, TrackRef};
    use mixtape_engine::Listen;
    use mixtape_userdata::settings::{LASTFM_SESSION, LASTFM_SHARED, store_chunked};

    let bench = bench();
    let running = bench.running();
    store_chunked(LASTFM_SHARED, Some("shared")).unwrap();
    store_chunked(LASTFM_SESSION, Some("session")).unwrap();
    let settings = running
        .desk
        .update_settings(|s| {
            s.lastfm.enabled = true;
            s.lastfm.api_key = " key ".to_owned();
            s.lastfm.username = "zoe".to_owned();
        })
        .unwrap();
    running.lastfm.apply(&settings);
    running.lastfm.apply(&settings);
    let status = bench.ok("lastfm_status", json!({}));
    assert_eq!(status["connected"], true);
    assert_eq!(status["username"], "zoe");
    assert!(!running.lastfm.session_lost());

    bench.ok("lastfm_disconnect", json!({}));
    let status = bench.ok("lastfm_status", json!({}));
    assert_eq!(status["connected"], false);
    assert_eq!(status["has_secret"], false);

    // Still told what plays, it has no account to send it to.
    let mut track = TrackRef::new(ProviderId::YtMusic, "song");
    running.lastfm.now_playing(&track, 0);
    track.title = Some("Song".to_owned());
    track.artist = Some("Band".to_owned());
    running.lastfm.now_playing(&track, 1);
    for title in ["", "Song"] {
        let heard = Listen::new(track.clone(), title.to_owned(), "Band".to_owned(), 1, 60_000);
        running.lastfm.listened(&heard);
    }
    assert!(!running.lastfm.session_lost());
}

#[test]
fn an_unknown_service_is_refused() {
    let bench = bench();
    let search = json!({ "provider": "tape", "query": "x" });
    assert_eq!(bench.refused("search", search), "unknown service: tape");
}

#[test]
fn a_picture_is_only_fetched_from_a_public_server() {
    let bench = bench();
    bench.refused("artwork_sample", json!({ "url": "http://127.0.0.1/cover.png" }));
}

#[test]
fn offline_there_are_no_lyrics_to_fetch() {
    let bench = bench();
    assert_eq!(bench.ok("lyrics", json!({ "track": track("song") })), Value::Null);
}

#[test]
fn an_export_is_listed_chosen_and_dropped() {
    let bench = bench();
    let export = r#"{"playlists":[{"name":"Road","items":[{"track":{"trackName":"A",
        "artistName":"B","albumName":"C","trackUri":"spotify:track:a"}}]}]}"#;
    bench.ok("import_export", json!({ "json": export }));
    let state = bench.ok("import_state", json!({}));
    assert_eq!(state["playlists"][0]["name"], "Road");
    bench.refused("import_export", json!({ "json": "{}" }));
    bench.refused("import_link", json!({ "link": "not a link" }));

    // Nothing selected: there is nothing to look for.
    bench.ok("import_select", json!({ "playlist": 0, "selected": false }));
    bench.ok("import_start", json!({}));
    bench.until("the import", |b| b.ok("import_state", json!({}))["step"] != "matching");
    // Entries that do not exist are left alone.
    let nowhere = json!({ "playlist": 9, "item": 9, "option": 9, "query": "" });
    bench.ok("import_choose", nowhere.clone());
    bench.ok("import_confirm", nowhere.clone());
    bench.ok("import_skip", nowhere);
    let names = json!({ "liked": "Liked", "untitled": "Untitled" });
    bench.ok("import_finish", json!({ "names": names, "youtube": false }));
    bench.ok("import_reset", json!({}));
    assert_eq!(bench.ok("import_state", json!({}))["playlists"], json!([]));
}
