//! LRCLIB: open lyrics database, <https://lrclib.net>. No account or key.
//!
//! Each record carries `syncedLyrics` (LRC per line), `plainLyrics` and, always,
//! `lyricsfile`: the Lyricsfile YAML, which timestamps each word when
//! `hasWordSync` is true. We take word by word if it exists, otherwise the LRC,
//! otherwise the text.

use serde::Deserialize;

use super::http;
use crate::{Body, Credit, Lyrics, Query, lrc, lyricsfile, plain_lines};

pub const BASE: &str = "https://lrclib.net/api";

/// Duration gap tolerated between the track and a record found by search: beyond
/// it, it is another version and the sync would be wrong.
const DURATION_SLACK_S: f64 = 3.0;

#[derive(Debug, Deserialize)]
struct Record {
    #[serde(default)]
    instrumental: bool,
    duration: Option<f64>,
    #[serde(rename = "hasWordSync", default)]
    has_word_sync: bool,
    #[serde(rename = "plainLyrics")]
    plain: Option<String>,
    #[serde(rename = "syncedLyrics")]
    synced: Option<String>,
    lyricsfile: Option<String>,
}

/// Looks up lyrics on LRCLIB. `Ok(None)`: no known lyrics.
pub fn fetch(
    base: &str,
    q: &Query,
) -> Result<Option<Lyrics>, String> {
    // Exact match: title, artist, album, duration (within 2 s, server-side).
    let mut params = vec![("track_name", q.title.clone()), ("artist_name", q.artist.clone())];
    if let Some(album) = &q.album {
        params.push(("album_name", album.clone()));
    }
    let seconds = q.duration_ms / 1000;
    if (1..=3600).contains(&seconds) {
        params.push(("duration", seconds.to_string()));
    }
    let reply = http::get(&format!("{base}/get"), &params)?;
    match reply.status {
        200 => {
            let record: Record = serde_json::from_str(&reply.body)
                .map_err(|e| format!("LRCLIB: unreadable response ({e})"))?;
            if let Some(found) = to_lyrics(&record) {
                return Ok(Some(found));
            }
        }
        404 => {}
        429 | 503 => return Err("LRCLIB: service busy, try again later".into()),
        status => return Err(format!("LRCLIB: HTTP {status}")),
    }
    // Broader search: the best record, with the right duration.
    let reply = http::get(
        &format!("{base}/search"),
        &[("track_name", q.title.clone()), ("artist_name", q.artist.clone())],
    )?;
    match reply.status {
        200 => {}
        429 | 503 => return Err("LRCLIB: service busy, try again later".into()),
        status => return Err(format!("LRCLIB: HTTP {status}")),
    }
    let records: Vec<Record> = serde_json::from_str(&reply.body)
        .map_err(|e| format!("LRCLIB: unreadable response ({e})"))?;
    Ok(best(records, q))
}

/// The finest record (word by word, then line, then text), and among equally fine
/// ones the closest to the track's duration.
fn best(
    records: Vec<Record>,
    q: &Query,
) -> Option<Lyrics> {
    let wanted = q.duration_ms as f64 / 1000.0;
    records
        .iter()
        .filter(|r| {
            wanted <= 0.0 || r.duration.is_none_or(|d| (d - wanted).abs() <= DURATION_SLACK_S)
        })
        .filter_map(|r| {
            let lyrics = to_lyrics(r)?;
            let gap = r.duration.map_or(f64::MAX, |d| (d - wanted).abs());
            Some((lyrics, gap))
        })
        .max_by(|(a, ga), (b, gb)| {
            a.rank()
                .cmp(&b.rank())
                .then_with(|| gb.partial_cmp(ga).unwrap_or(std::cmp::Ordering::Equal))
        })
        .map(|(lyrics, _)| lyrics)
}

fn to_lyrics(r: &Record) -> Option<Lyrics> {
    if r.instrumental {
        return None;
    }
    let credit = Credit::Lrclib;
    // Lyricsfile: only if it brings word timings (otherwise the LRC is enough).
    if r.has_word_sync
        && let Some(yaml) = r.lyricsfile.as_deref()
        && let Ok(Some(body @ Body::Synced(_))) = lyricsfile::parse(yaml)
    {
        let lyrics = Lyrics { body, credit: credit.clone() };
        if lyrics.word_synced() {
            return Some(lyrics);
        }
    }
    if let Some(synced) = r.synced.as_deref() {
        let lines = lrc::parse_lrc(synced);
        if !lines.is_empty() {
            return Some(Lyrics::synced(lines, credit));
        }
    }
    // No LRC: the Lyricsfile lines, then the text.
    if let Some(yaml) = r.lyricsfile.as_deref()
        && let Ok(Some(body)) = lyricsfile::parse(yaml)
    {
        return Some(Lyrics { body, credit });
    }
    let plain = plain_lines(r.plain.as_deref()?)?;
    Some(Lyrics { body: Body::Plain(plain), credit })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::testutil::serve;

    const FILE: &str = "version: '1.0'\nmetadata: {title: a, artist: b}\nlines:\n  - text: 'Hi there'\n    start_ms: 1000\n    end_ms: 2000\n    words:\n      - {text: 'Hi ', start_ms: 1000, end_ms: 1400}\n      - {text: 'there', start_ms: 1400, end_ms: 2000}\n";

    fn query() -> Query {
        Query {
            title: "Song".into(),
            artist: "Band".into(),
            album: Some("Album".into()),
            duration_ms: 200_000,
            ..Default::default()
        }
    }

    fn record(extra: serde_json::Value) -> serde_json::Value {
        let mut base = serde_json::json!({
            "id": 1, "trackName": "Song", "artistName": "Band", "duration": 200,
            "instrumental": false, "hasWordSync": false,
            "plainLyrics": "one\ntwo", "syncedLyrics": "[00:01.00]one\n[00:02.00]two",
            "lyricsfile": "version: '1.0'\nmetadata: {title: a, artist: b}\n",
        });
        if let (Some(b), Some(e)) = (base.as_object_mut(), extra.as_object()) {
            b.extend(e.clone());
        }
        base
    }

    #[test]
    fn word_sync_comes_from_the_lyricsfile() {
        let r: Record = serde_json::from_value(record(
            serde_json::json!({"hasWordSync": true, "lyricsfile": FILE}),
        ))
        .unwrap();
        let l = to_lyrics(&r).unwrap();
        assert!(l.word_synced());
        assert_eq!(l.credit, Credit::Lrclib);
    }

    #[test]
    fn without_word_sync_the_lrc_is_used() {
        let r: Record = serde_json::from_value(record(serde_json::json!({}))).unwrap();
        let l = to_lyrics(&r).unwrap();
        assert!(!l.word_synced());
        assert!(matches!(l.body, Body::Synced(ref lines) if lines.len() == 2));
    }

    #[test]
    fn a_broken_lyricsfile_falls_back_to_the_lrc() {
        let r: Record = serde_json::from_value(record(
            serde_json::json!({"hasWordSync": true, "lyricsfile": "version: '9.9'"}),
        ))
        .unwrap();
        assert!(matches!(to_lyrics(&r).unwrap().body, Body::Synced(_)));
    }

    #[test]
    fn plain_text_and_instrumental() {
        let r: Record =
            serde_json::from_value(record(serde_json::json!({"syncedLyrics": null}))).unwrap();
        // The fixture's Lyricsfile is empty: falls back to plain text.
        assert_eq!(to_lyrics(&r).unwrap().body, Body::Plain(vec!["one".into(), "two".into()]));
        let i: Record =
            serde_json::from_value(record(serde_json::json!({"instrumental": true}))).unwrap();
        assert!(to_lyrics(&i).is_none());
    }

    #[test]
    fn search_keeps_the_finest_record_of_the_right_duration() {
        let records: Vec<Record> = serde_json::from_value(serde_json::json!([
            record(serde_json::json!({"duration": 260, "hasWordSync": true, "lyricsfile": FILE})),
            record(serde_json::json!({"duration": 201})),
            record(serde_json::json!({"duration": 200, "syncedLyrics": null})),
        ]))
        .unwrap();
        // The word-by-word version is 60 s longer: another edition, discarded.
        let l = best(records, &query()).unwrap();
        assert!(!l.word_synced());
        assert!(matches!(l.body, Body::Synced(_)));
    }

    #[test]
    fn talks_to_the_server_exact_match_first() {
        let exact =
            record(serde_json::json!({"hasWordSync": true, "lyricsfile": FILE})).to_string();
        let (base, server) = serve(vec![(200, exact)]);
        let l = fetch(&base, &query()).unwrap().unwrap();
        assert!(l.word_synced());
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0].starts_with(
                "GET /get?track_name=Song&artist_name=Band&album_name=Album&duration=200 "
            ),
            "{}",
            requests[0]
        );
    }

    #[test]
    fn falls_back_to_the_search_on_a_404() {
        let found = serde_json::json!([record(serde_json::json!({}))]).to_string();
        let (base, server) =
            serve(vec![(404, r#"{"name":"TrackNotFound","statusCode":404}"#.into()), (200, found)]);
        let l = fetch(&base, &query()).unwrap().unwrap();
        assert!(matches!(l.body, Body::Synced(_)));
        let requests = server.join().unwrap();
        assert!(
            requests[1].starts_with("GET /search?track_name=Song&artist_name=Band "),
            "{}",
            requests[1]
        );
    }

    #[test]
    fn nothing_found_is_not_an_error() {
        let (base, _server) = serve(vec![(404, "{}".into()), (200, "[]".into())]);
        assert_eq!(fetch(&base, &query()).unwrap(), None);
    }
}
