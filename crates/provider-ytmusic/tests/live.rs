//! End-to-end runs against the real service. Ignored by default (network, changing service):
//! `cargo test -p mixtape-provider-ytmusic --test live -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mixtape_provider::AudioSource;
use mixtape_provider_ytmusic::YtMusic;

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
