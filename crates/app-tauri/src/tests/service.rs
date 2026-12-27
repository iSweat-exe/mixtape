//! A pretend YouTube Music on this computer, and what the application shows of it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use mixtape_engine::Services;
use mixtape_provider_ytmusic::{Endpoints, YtMusic};
use serde_json::{Value, json};

use super::{Bench, bench, text};

fn runs(label: &str) -> Value {
    json!({ "runs": [{ "text": label }] })
}

fn column(label: &str) -> Value {
    json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": runs(label) } })
}

fn link(
    id: &str,
    page: &str,
) -> Value {
    json!({ "browseEndpoint": { "browseId": id, "browseEndpointContextSupportedConfigs":
        { "browseEndpointContextMusicConfig": { "pageType": page } } } })
}

/// One page with something for each reader: the parts are looked for anywhere in an answer.
fn page() -> String {
    let song = json!({ "musicResponsiveListItemRenderer": {
        "playlistItemData": { "videoId": "found" },
        "flexColumns": [column("Song"), column("Band")],
    } });
    let artist = json!({ "musicResponsiveListItemRenderer": {
        "navigationEndpoint": link("UC1", "MUSIC_PAGE_TYPE_ARTIST"),
        "flexColumns": [column("Band"), column("Artist")],
    } });
    let next = json!({ "playlistPanelVideoRenderer": {
        "videoId": "follows", "title": runs("After"), "longBylineText": runs("Band"),
        "lengthText": runs("3:45"),
    } });
    let shelf = json!({ "musicCarouselShelfRenderer": {
        "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": runs("For you") } },
        "contents": [{ "musicTwoRowItemRenderer": {
            "title": runs("Record"), "subtitle": runs("Band"),
            "navigationEndpoint": link("MPREb_1", "MUSIC_PAGE_TYPE_ALBUM"),
        } }],
    } });
    let episode = json!({ "musicMultiRowListItemRenderer": {
        "title": runs("Episode"), "onTap": { "watchEndpoint": { "videoId": "episode" } },
    } });
    let header = json!({ "musicResponsiveHeaderRenderer": { "title": runs("Show") } });
    json!([header, song, artist, next, shelf, episode]).to_string()
}

fn answer(
    stream: TcpStream,
    body: &str,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        line.clear();
    }
    std::io::copy(&mut reader.by_ref().take(length), &mut std::io::sink())?;
    write!(
        reader.into_inner(),
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

impl Bench {
    /// Puts the pretend service in the place of the real one.
    fn pretend_youtube(&self) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            let page = page();
            for stream in listener.incoming().flatten() {
                // The other side may have stopped waiting.
                let _ = answer(stream, &page);
            }
        });
        let endpoints = Endpoints {
            music: address.clone(),
            player: address,
            clients: None,
            solver: None,
        };
        let mut services = Services::default();
        services.ytmusic = YtMusic::with_endpoints(None, endpoints);
        *self.running().services.lock().unwrap() = Arc::new(services);
    }
}

#[test]
fn pages_of_the_service_are_shown() {
    let bench = bench();
    bench.pretend_youtube();
    let found = bench.ok("search", json!({ "provider": "ytmusic", "query": " song " }));
    assert_eq!(found["tracks"][0]["id"], "found");
    assert_eq!(found["artists"][0]["title"], "Band");

    let home = bench.ok("home", json!({ "next": null })).to_string();
    assert!(home.contains("For you") && home.contains("Record"), "{home}");
    bench.ok("home", json!({ "next": "more" }));
    assert_eq!(bench.ok("artist_photo", json!({ "name": "band" }))["id"], "UC1");
    assert_eq!(bench.ok("artist_photo", json!({ "name": "nobody" })), Value::Null);
    bench.ok("artist", json!({ "id": "UC1" }));
    let album = bench.ok("album", json!({ "id": "MPREb_1" }));
    assert_eq!(album["tracks"][0]["title"], "Song");

    bench.ok("album", json!({ "id": "MPSPshow" }));
    let podcast = bench.ok("podcast", json!({ "id": "MPSPshow" }));
    assert_eq!(podcast["title"], "Show");
    assert_eq!(podcast["tracks"][0]["id"], "episode");
    let older = bench.ok("podcast_more", json!({ "show": "Show", "next": "older" }));
    assert_eq!(older["tracks"][0]["artist"], "Show");
    // Nobody is signed in.
    assert_eq!(bench.ok("account_library", json!({}))["playlists"], json!([]));
}

#[test]
fn an_import_finds_its_tracks_and_makes_a_playlist() {
    let bench = bench();
    bench.pretend_youtube();
    let export = r#"{"playlists":[{"name":"Matched","items":[{"track":{"trackName":"Song",
        "artistName":"Band","albumName":"C","trackUri":"spotify:track:a"}}]}]}"#;
    bench.ok("import_export", json!({ "json": export }));
    bench.ok("import_start", json!({}));
    bench.until("the match", |b| b.ok("import_state", json!({}))["step"] == "review");
    let state = bench.ok("import_state", json!({}));
    assert_eq!(state["matched"], 1, "{state}");
    let nowhere = json!({ "playlist": 7, "item": 7, "query": "song" });
    assert_eq!(bench.refused("import_search", nowhere), "unknown track");
    bench.ok("import_search", json!({ "playlist": 0, "item": 0, "query": "song" }));
    bench.ok("import_choose", json!({ "playlist": 0, "item": 0, "option": 0 }));
    bench.ok("import_confirm", json!({ "playlist": 0, "item": 0 }));

    let names = json!({ "liked": "Liked", "untitled": "Untitled" });
    bench.ok("import_finish", json!({ "names": names, "youtube": false }));
    let made = bench.ok("import_state", json!({}))["created"][0].clone();
    assert_eq!(made["title"], "Matched");
    let playlist = bench.ok("playlist", json!({ "id": made["id"] }));
    assert_eq!(playlist["tracks"][0]["id"], "found");
    bench.ok("import_reset", json!({}));
}

#[test]
fn the_radio_goes_on_when_the_queue_ends() {
    let bench = bench();
    bench.pretend_youtube();
    let song = bench.ok("local_files", json!({ "paths": [text(&bench.silence("last.wav"))] }));
    bench.ok("play_list", json!({ "tracks": song, "index": 0 }));
    bench.ok("clear_upcoming", json!({}));
    let radio = |on: bool| {
        bench.running().desk.update_settings(|s| s.audio.radio = on).unwrap();
    };
    radio(true);
    bench.until("the radio", |b| {
        b.ok("snapshot", json!({}))["queue"].to_string().contains("follows")
    });
    radio(false);
}
