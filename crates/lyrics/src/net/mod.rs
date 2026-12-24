//! Network lyrics sources and on-disk cache (desktop only).
//!
//! Everything is blocking: run it in the background. Choosing between the two
//! sources ([`pick`]) and cleaning queries ([`Query::cleaned`]) live in the crate
//! root and are portable; only what talks to `ureq` and the disk is here.

mod cache;
mod http;
mod lrclib;
#[cfg(test)]
mod testutil;
mod unison;

use std::sync::mpsc;

use crate::{Lyrics, Query, pick};

/// Looks up lyrics (blocking: run in the background). `Ok(None)`: no known lyrics
/// for this track. Offline: disk cache only.
pub fn fetch(
    query: &Query,
    offline: bool,
) -> Result<Option<Lyrics>, String> {
    let dir = cache::default_dir();
    fetch_with(query, offline, dir.as_deref(), unison::BASE, lrclib::BASE)
}

fn fetch_with(
    query: &Query,
    offline: bool,
    cache_dir: Option<&std::path::Path>,
    unison_base: &str,
    lrclib_base: &str,
) -> Result<Option<Lyrics>, String> {
    let q = query.cleaned();
    if q.title.is_empty() {
        return Ok(None);
    }
    if let Some(hit) = cache::load(cache_dir, &q) {
        return Ok(hit);
    }
    if offline {
        return Ok(None);
    }
    // Both sources are asked at once: a slow one then costs no more than its own delay.
    let (answer, lrclib_answer) = mpsc::channel();
    let (base, asked) = (lrclib_base.to_owned(), q.clone());
    std::thread::spawn(move || {
        // Nobody listens anymore when Unison alone was enough.
        let _ = answer.send(lrclib::fetch(&base, &asked));
    });
    let unison = unison::fetch(unison_base, &q);
    // Word by word from Unison: nothing better to look for.
    if let Ok(Some(found)) = &unison
        && found.word_synced()
    {
        cache::store(cache_dir, &q, Some(found));
        return Ok(Some(found.clone()));
    }
    let lrclib = lrclib_answer.recv().unwrap_or_else(|_| Err("LRCLIB: no answer".into()));
    let both_answered = unison.is_ok() && lrclib.is_ok();
    let result = pick(unison, lrclib)?;
    // An absence is only remembered if both sources answered.
    if result.is_some() || both_answered {
        cache::store(cache_dir, &q, result.as_ref());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    /// Against the real services (network required):
    /// `cargo test -p mixtape-lyrics live_services -- --ignored --nocapture`.
    #[test]
    #[ignore = "network"]
    fn live_services() {
        let q = Query {
            title: "Explorer".into(),
            artist: "Justice".into(),
            album: Some("Hyperdrama".into()),
            duration_ms: 249_000,
            video_id: Some("Ugr4KKK_SqY".into()),
            isrc: None,
        };
        let unison = unison::fetch(unison::BASE, &q)
            .expect("Unison responds")
            .expect("Unison has the track");
        println!("Unison: word by word = {}, credit = {:?}", unison.word_synced(), unison.credit);
        assert!(unison.word_synced(), "Unison must give word-by-word timings");
        if let Body::Synced(lines) = &unison.body {
            let first = &lines[0];
            println!(
                "1st line: {:?} ({} words) {}..{:?}",
                first.text,
                first.words.len(),
                first.start_ms,
                first.end_ms
            );
            assert!(lines.windows(2).all(|w| w[0].start_ms <= w[1].start_ms));
            assert!(
                lines
                    .iter()
                    .flat_map(|l| &l.words)
                    .all(|w| w.end_ms.is_some_and(|e| e >= w.start_ms))
            );
        }
        let lrclib = lrclib::fetch(lrclib::BASE, &q)
            .expect("LRCLIB responds")
            .expect("LRCLIB has the track");
        println!("LRCLIB: word by word = {}", lrclib.word_synced());
        assert!(lrclib.word_synced(), "LRCLIB must give word-by-word timings (Lyricsfile)");
        if let Body::Synced(lines) = &lrclib.body {
            println!("1st line: {:?} ({} words)", lines[0].text, lines[0].words.len());
        }
        let none = Query {
            title: "zzzz not found qqqq".into(),
            artist: "nobody".into(),
            ..Default::default()
        };
        println!(
            "unknown: unison={:?} lrclib={:?}",
            unison::fetch(unison::BASE, &none).map(|o| o.is_some()),
            lrclib::fetch(lrclib::BASE, &none).map(|o| o.is_some())
        );
    }
}
