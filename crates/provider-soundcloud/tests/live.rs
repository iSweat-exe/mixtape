//! End-to-end run against the real service. Ignored by default (network, changing service):
//! `MIXTAPE_SC_CLIENT_ID=… cargo test -p mixtape-provider-soundcloud --test live -- --ignored --nocapture`.
//!
//! The scheduled CI job (`.github/workflows/extractors.yml`) runs it with a client id kept in
//! the repository secrets; without one the test only says so.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mixtape_provider::AudioSource;
use mixtape_provider_soundcloud::{Credentials, SoundCloud};

#[test]
#[ignore]
fn search_and_stream() {
    let Some(client_id) = std::env::var("MIXTAPE_SC_CLIENT_ID").ok().filter(|v| !v.is_empty())
    else {
        println!("MIXTAPE_SC_CLIENT_ID is not set: nothing checked");
        return;
    };
    let sc = SoundCloud::new(Some(Credentials::WebClientId(client_id)));
    let tracks = sc.search_tracks("daft punk", 10).expect("search");
    println!("{} tracks", tracks.len());
    let track = tracks.iter().find(|t| t.is_playable()).expect("at least one playable track");
    println!("{} — {}", track.title, track.artist());
    match sc.stream(track.id).expect("stream") {
        AudioSource::Http { url, headers } => {
            let info = mixtape_audio::probe(&mixtape_audio::SourceSpec::Http { url, headers })
                .expect("decodable stream");
            println!("decodable stream: {info:?}");
        }
        AudioSource::Hls { url, headers, container } => {
            let info =
                mixtape_audio::probe(&mixtape_audio::SourceSpec::Hls { url, headers, container })
                    .expect("decodable stream");
            println!("decodable HLS stream: {info:?}");
        }
        other => println!("stream: {other:?}"),
    }
}
