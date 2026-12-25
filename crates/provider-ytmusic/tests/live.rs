//! End-to-end runs against the real service. Ignored by default (network, changing service):
//! `cargo test -p mixtape-provider-ytmusic --test live -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mixtape_provider::AudioSource;
use mixtape_provider_ytmusic::{Cookies, YtMusic};

#[test]
#[ignore]
fn search_album_artist_stream() {
    let yt = YtMusic::new(None);
    let r = yt.search_all("Daft Punk Get Lucky").expect("search");
    println!("{} tracks, {} albums, {} artists", r.songs.len(), r.albums.len(), r.artists.len());
    for s in r.songs.iter().take(3) {
        println!(
            "  {} — {} [{:?}] {:?} {:?}",
            s.title,
            s.artist(),
            s.album.as_ref().map(|a| &a.title),
            s.duration_ms,
            s.video_id
        );
    }
    let song = r.songs.first().expect("at least one track");
    assert!(song.duration_ms.is_some() && !song.artists.is_empty());

    if let Some(album) = r.albums.first() {
        let page = yt.album(&album.id).expect("album");
        println!(
            "album {} — {} ({:?}): {} tracks",
            page.title,
            page.artist,
            page.year,
            page.tracks.len()
        );
        assert!(!page.tracks.is_empty());
    }
    if let Some(artist) = r.artists.first() {
        let page = yt.artist(&artist.id).expect("artist");
        println!("artist {}: {} tracks, {} albums", page.name, page.songs.len(), page.albums.len());
        assert!(!page.name.is_empty());
    }
    match yt.stream(&song.video_id).expect("stream") {
        AudioSource::Http { url, headers } => {
            let info = mixtape_audio::probe(&mixtape_audio::SourceSpec::Http { url, headers })
                .expect("decodable stream");
            println!("decodable stream: {info:?}");
        }
        other => println!("stream: {other:?}"),
    }
}

/// Milestone 7 criterion: a Spotify track plays through YouTube Music, without a Spotify account.
#[test]
#[ignore]
fn spotify_track_plays_through_ytmusic() {
    use mixtape_provider::matching::{Match, find_equivalent};
    let id = mixtape_provider_spotify::public::track_id(
        "https://open.spotify.com/track/69kOkLUCkxIZYexIgSG8rq",
    )
    .unwrap();
    let meta = mixtape_provider_spotify::public::track(&id).expect("Spotify metadata");
    let want = mixtape_provider_spotify::public::track_ref(&id, &meta);
    println!("Spotify: {:?} — {:?} ({:?} ms)", want.title, want.artist, want.duration_ms);

    let yt = YtMusic::new(None);
    let found = futures::executor::block_on(find_equivalent(&yt, &want)).expect("search");
    let Match::Certain(c) = found else { panic!("match not safe: {found:?}") };
    println!("YouTube Music: {} — {:?} ({})", c.meta.title, c.meta.artists, c.track.id);
    let AudioSource::Http { url, headers } = yt.stream(&c.track.id).expect("stream") else {
        panic!()
    };
    let info =
        mixtape_audio::probe(&mixtape_audio::SourceSpec::Http { url, headers }).expect("decodable");
    println!("decoded duration: {:?}", info.duration);
}

#[test]
#[ignore]
fn artist_photos_are_found_by_name() {
    let yt = YtMusic::new(None);
    for name in ["Ninajirachi", "Daft Punk"] {
        let url = yt.artist_photo(name, None).expect("search");
        println!("{name} : {url:?}");
        assert!(url.is_some_and(|u| u.starts_with("https://")), "{name}");
    }
    assert_eq!(
        yt.artist_photo("zzqx artist who does not exist 93821", None).expect("search"),
        None
    );
}

/// What the search for an equivalent sees, to understand a wrong or missing match.
/// Change the three values to the track that fails.
#[test]
#[ignore]
fn equivalent_candidates() {
    use mixtape_provider::{Kind, Provider, TrackRef, matching};

    let want = TrackRef {
        title: Some("Da Funk".into()),
        artist: Some("Daft Punk".into()),
        duration_ms: Some(328_000),
        ..TrackRef::new(mixtape_provider::ProviderId::Deezer, "0")
    };
    let yt = YtMusic::new(None);
    let query = matching::query_for(&want).unwrap();
    for (name, items) in [
        ("songs", futures::executor::block_on(yt.search(&query, Kind::Track))),
        ("wide", futures::executor::block_on(yt.search_wide(&query))),
    ] {
        println!("-- {name}");
        for item in items.expect("search") {
            if let mixtape_provider::Item::Track { track, meta } = item {
                let (score, _) = matching::score(&want, &meta);
                println!(
                    "{score:.2} {} — {:?} {:?} {}",
                    meta.title, meta.artists, meta.duration_ms, track.id
                );
            }
        }
    }
    println!(
        "-- decided: {:?}",
        futures::executor::block_on(matching::find_equivalent(&yt, &want))
    );
}

/// The source must come from our own requests: `yt-dlp`, if it is installed, would hide that
/// YouTube no longer serves any of our clients. It gives no header.
fn decode_ours(source: AudioSource) -> Result<std::time::Duration, String> {
    let AudioSource::Http { url, headers } = source else {
        return Err("not an address".into());
    };
    if headers.is_empty() {
        return Err("played by yt-dlp only".into());
    }
    let info = mixtape_audio::probe(&mixtape_audio::SourceSpec::Http { url, headers })
        .map_err(|e| e.to_string())?;
    info.duration.ok_or_else(|| "no duration".into())
}

/// Tracks of all kinds. One may disappear: YouTube has a problem with us when several fail.
#[test]
#[ignore]
fn direct_streams() {
    let yt = YtMusic::new(None);
    let videos = [
        "dQw4w9WgXcQ",
        "kJQP7kiw5Fk",
        "fJ9rUzIMcZQ",
        "9bZkp7q19f0",
        "JGwWNGJdvx8",
        "60ItHLz5WEA",
        // Twenty minutes: a file that has to be fetched in pieces.
        "UBMk30rjy0o",
        "XqZsoesa55w",
        "hTWKbfoikeg",
    ];
    let play = |video: &str| {
        let start = std::time::Instant::now();
        let source = yt.stream(video).map_err(|e| e.to_string());
        let opened = start.elapsed();
        let found = source.and_then(decode_ours);
        println!("{video}: {found:?}, opened in {opened:?}, read in {:?}", start.elapsed());
        found.is_err()
    };
    // Two at a time: reading the length of a track downloads it.
    let failed: usize = std::thread::scope(|scope| {
        let halves: Vec<_> = videos
            .chunks(videos.len() / 2)
            .map(|half| scope.spawn(|| half.iter().filter(|video| play(video)).count()))
            .collect();
        halves.into_iter().map(|half| half.join().unwrap()).sum()
    });
    assert!(failed <= 2, "{failed} of {} tracks do not play", videos.len());
}

/// Bun in the place of a phone's web view: the same engine as on iPhone.
#[derive(Debug)]
struct Bun;

impl mixtape_provider_ytmusic::ScriptRunner for Bun {
    fn run(
        &self,
        script: &str,
        input: &str,
    ) -> Result<String, String> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        // A context of its own: the player finds nothing of Bun in it.
        const HOST: &str = "const vm = require('node:vm'); \
            const [script, input] = JSON.parse(require('node:fs').readFileSync(0, 'utf8')); \
            const context = vm.createContext({ input, URL, URLSearchParams }); \
            process.stdout.write(vm.runInContext(`(function (input) {${script}\n})(input)`, context));";
        let mut bun = Command::new("bun")
            .args(["-e", HOST])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("bun: {e}"))?;
        let question = serde_json::to_vec(&[script, input]).unwrap();
        bun.stdin.take().unwrap().write_all(&question).map_err(|e| e.to_string())?;
        let output = bun.wait_with_output().map_err(|e| e.to_string())?;
        String::from_utf8(output.stdout).map_err(|e| e.to_string())
    }
}

/// The addresses that YouTube's own player has to read. Needs Bun.
#[test]
#[ignore]
fn solved_streams() {
    mixtape_provider_ytmusic::set_script_runner(std::sync::Arc::new(Bun));
    let yt = YtMusic::new(None);
    for video in ["dQw4w9WgXcQ", "kJQP7kiw5Fk"] {
        let start = std::time::Instant::now();
        let source = yt.debug_solved_stream(video).expect("solved");
        println!("{video}: solved in {:?}", start.elapsed());
        println!("{video}: {:?}", decode_ours(source).expect("decodable"));
    }
}

/// A track reserved for adults, with the account whose `Cookie` header is in
/// `MIXTAPE_YT_COOKIE`. Checks nothing without it.
#[test]
#[ignore]
fn restricted_stream() {
    let Some(cookies) = std::env::var("MIXTAPE_YT_COOKIE")
        .ok()
        .and_then(|header| Cookies::session(&header))
    else {
        println!("MIXTAPE_YT_COOKIE is not set: nothing checked");
        return;
    };
    mixtape_provider_ytmusic::set_script_runner(std::sync::Arc::new(Bun));
    let source = YtMusic::new(Some(cookies)).debug_solved_stream("UBS4Gi1y_nc").expect("solved");
    println!("{:?}", decode_ours(source).expect("decodable"));
}

/// Podcasts: found by name, their episodes read page after page, and played.
#[test]
#[ignore]
fn podcast_search_page_and_stream() {
    let yt = YtMusic::new(None);
    let shows = yt.search_podcasts("hugo decrypte").expect("podcasts");
    let found = yt.search_episodes("hugo decrypte").expect("episodes");
    println!("{} shows, {} episodes", shows.len(), found.len());
    assert!(!found.is_empty() && found.iter().all(|e| !e.artists.is_empty()));

    let show = shows.first().expect("at least one show");
    let page = yt.podcast(&show.id).expect("page");
    println!("{} — {}: {} episodes", page.title, page.author, page.latest.episodes.len());
    assert!(page.latest.episodes.iter().all(|e| e.duration_ms.is_some()));

    let next = page.latest.next.as_deref().expect("older episodes");
    let older = yt.podcast_more(&page.title, next).expect("older episodes");
    println!("{} older episodes, more after: {}", older.episodes.len(), older.next.is_some());
    let first = page.latest.episodes.first().expect("an episode");
    assert!(!older.episodes.is_empty());
    assert!(older.episodes.iter().all(|e| e.video_id != first.video_id));

    let AudioSource::Http { url, headers } = yt.stream(&first.video_id).expect("stream") else {
        panic!("an episode is a file");
    };
    let info = mixtape_audio::probe(&mixtape_audio::SourceSpec::Http { url, headers })
        .expect("decodable stream");
    println!("{} [{:?}]: {info:?}", first.title, first.duration_ms);
    let after = yt.radio(&first.video_id).expect("what follows an episode");
    println!("followed by {:?}", after.iter().take(4).map(|s| &s.title).collect::<Vec<_>>());
}
