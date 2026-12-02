//! Unison : paroles communautaires de Better Lyrics, <https://unison.betterlyrics.org>.
//!
//! Lecture seule, sans clé : `GET /lyrics` par identifiant YouTube (`v`), ISRC ou
//! titre et artiste. La réponse enveloppe `{ success, data }` ; `data.format` vaut
//! `ttml` (mot par mot quand `syncType` est `richsync`), `lrc` ou `plain`.
//!
//! **Attribution obligatoire** : « Lyrics from Unison · submitted by … », les deux
//! parties liées ([`super::unison_song_url`], [`super::unison_curator_url`]). Elle
//! est portée par [`Credit::Unison`] et affichée sous les paroles. Les données sont
//! sous licence « Unison Community License 1.0 » : usage permis aux projets libres
//! (Mixtape est sous GPL-3.0) qui ne font pas payer ces paroles.

use serde::Deserialize;

use super::{Body, Credit, Line, Lyrics, Query, Submitter, http, lrc, plain_lines, ttml};

pub const BASE: &str = "https://unison.betterlyrics.org";

#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(default)]
    success: bool,
    data: Option<Data>,
}

#[derive(Debug, Deserialize)]
struct Data {
    #[serde(rename = "videoId")]
    video_id: Option<String>,
    #[serde(default)]
    format: String,
    #[serde(default)]
    lyrics: String,
    submitter: Option<Who>,
}

#[derive(Debug, Deserialize)]
struct Who {
    #[serde(rename = "keyId")]
    key_id: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

/// Cherche les paroles chez Unison : d'abord par identifiant YouTube, puis par
/// ISRC (ou titre et artiste). `Ok(None)` : Unison n'en a pas.
pub fn fetch(base: &str, q: &Query) -> Result<Option<Lyrics>, String> {
    for params in attempts(q) {
        if let Some(found) = request(base, &params)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Les requêtes à essayer, de la plus sûre à la plus large.
fn attempts(q: &Query) -> Vec<Vec<(&'static str, String)>> {
    let mut out = Vec::new();
    if let Some(v) = &q.video_id {
        out.push(vec![("v", v.clone())]);
    }
    let mut by_name = Vec::new();
    // L'ISRC prime ; titre et artiste lui servent de secours côté serveur.
    if let Some(isrc) = &q.isrc {
        by_name.push(("isrc", isrc.clone()));
    }
    by_name.push(("song", q.title.clone()));
    by_name.push(("artist", q.artist.clone()));
    if let Some(album) = &q.album {
        by_name.push(("album", album.clone()));
    }
    if q.duration_ms > 0 {
        by_name.push(("duration", (q.duration_ms / 1000).to_string()));
    }
    out.push(by_name);
    out
}

fn request(base: &str, params: &[(&str, String)]) -> Result<Option<Lyrics>, String> {
    let reply = http::get(&format!("{base}/lyrics"), params)?;
    match reply.status {
        200 => parse_reply(&reply.body),
        // Rien pour cette piste, ou identifiant que le serveur ne comprend pas.
        400 | 404 => Ok(None),
        429 => Err("Unison : trop de requêtes, réessayez plus tard".into()),
        503 => Err("Unison : service occupé, réessayez plus tard".into()),
        status => Err(format!("Unison : HTTP {status}")),
    }
}

/// Lit la réponse de `GET /lyrics`.
fn parse_reply(body: &str) -> Result<Option<Lyrics>, String> {
    let envelope: Envelope =
        serde_json::from_str(body).map_err(|e| format!("Unison : réponse illisible ({e})"))?;
    let Some(data) = envelope.data.filter(|_| envelope.success) else {
        return Ok(None);
    };
    let Some(body) = body_of(&data) else {
        return Ok(None);
    };
    let submitter = data.submitter.and_then(|who| {
        Some(Submitter {
            name: who.display_name.filter(|n| !n.trim().is_empty())?,
            key_id: who.key_id.filter(|k| !k.is_empty())?,
        })
    });
    Ok(Some(Lyrics {
        body,
        credit: Credit::Unison {
            video_id: data.video_id.filter(|v| !v.is_empty()),
            submitter,
        },
    }))
}

fn body_of(data: &Data) -> Option<Body> {
    let text = data.lyrics.as_str();
    let format = match data.format.as_str() {
        "ttml" | "lrc" | "plain" => data.format.as_str(),
        // Format inconnu : on devine d'après le contenu.
        _ if text.trim_start().starts_with('<') => "ttml",
        _ if text.contains('[') => "lrc",
        _ => "plain",
    };
    match format {
        "ttml" => synced(ttml::parse(text).ok()?),
        "lrc" => synced(lrc::parse_lrc(text)),
        _ => plain_lines(text).map(Body::Plain),
    }
}

fn synced(lines: Vec<Line>) -> Option<Body> {
    (!lines.is_empty()).then_some(Body::Synced(lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::testutil::serve;

    fn query() -> Query {
        Query {
            title: "Explorer".into(),
            artist: "Justice".into(),
            album: Some("Hyperdrama".into()),
            duration_ms: 249_000,
            video_id: Some("Ugr4KKK_SqY".into()),
            isrc: Some("FR8EU2300090".into()),
        }
    }

    const TTML: &str = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body><div><p begin="1.000" end="2.000"><span begin="1.000" end="1.500">Hello </span><span begin="1.500" end="2.000">world</span></p></div></body></tt>"#;

    fn reply(format: &str, lyrics: &str) -> String {
        serde_json::json!({
            "success": true,
            "data": {
                "id": 13529,
                "videoId": "Ugr4KKK_SqY",
                "format": format,
                "syncType": "richsync",
                "lyrics": lyrics,
                "submitter": { "keyId": "abc123", "displayName": "Camille" },
            }
        })
        .to_string()
    }

    #[test]
    fn builds_the_queries_from_the_most_certain_to_the_widest() {
        let a = attempts(&query());
        assert_eq!(a.len(), 2);
        assert_eq!(a[0], vec![("v", "Ugr4KKK_SqY".to_owned())]);
        let names: Vec<&str> = a[1].iter().map(|(k, _)| *k).collect();
        assert_eq!(names, ["isrc", "song", "artist", "album", "duration"]);
        assert_eq!(a[1][4].1, "249");
        let bare = Query {
            title: "t".into(),
            artist: "a".into(),
            ..Default::default()
        };
        let a = attempts(&bare);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].len(), 2);
    }

    #[test]
    fn a_richsync_reply_gives_words_and_the_credit() {
        let lyrics = parse_reply(&reply("ttml", TTML)).unwrap().unwrap();
        assert!(lyrics.word_synced());
        let Body::Synced(lines) = &lyrics.body else {
            panic!("synchronisé attendu");
        };
        assert_eq!(lines[0].text, "Hello world");
        assert_eq!(
            lyrics.credit,
            Credit::Unison {
                video_id: Some("Ugr4KKK_SqY".into()),
                submitter: Some(Submitter {
                    name: "Camille".into(),
                    key_id: "abc123".into()
                }),
            }
        );
    }

    #[test]
    fn lrc_plain_and_unknown_formats() {
        let lrc = parse_reply(&reply("lrc", "[00:01.00]a\n[00:02.00]b")).unwrap().unwrap();
        assert!(!lrc.word_synced());
        assert!(matches!(lrc.body, Body::Synced(ref l) if l.len() == 2));
        let plain = parse_reply(&reply("plain", "un\ndeux")).unwrap().unwrap();
        assert_eq!(plain.body, Body::Plain(vec!["un".into(), "deux".into()]));
        let guessed = parse_reply(&reply("???", TTML)).unwrap().unwrap();
        assert!(guessed.word_synced());
    }

    #[test]
    fn a_missing_submitter_does_not_drop_the_lyrics() {
        let body = serde_json::json!({"success": true, "data": {"format": "plain", "lyrics": "a"}})
            .to_string();
        let l = parse_reply(&body).unwrap().unwrap();
        assert_eq!(
            l.credit,
            Credit::Unison {
                video_id: None,
                submitter: None
            }
        );
    }

    #[test]
    fn failures_and_empty_answers() {
        assert_eq!(parse_reply(r#"{"success":false,"error":"Not found","code":"NOT_FOUND"}"#).unwrap(), None);
        assert_eq!(parse_reply(&reply("ttml", "<tt/>")).unwrap(), None, "TTML sans ligne");
        assert!(parse_reply("pas du json").is_err());
    }

    #[test]
    fn talks_to_the_server_and_falls_back_to_the_name_search() {
        let (base, server) = serve(vec![
            (404, r#"{"success":false,"error":"Not found","code":"NOT_FOUND"}"#.into()),
            (200, reply("ttml", TTML)),
        ]);
        let found = fetch(&base, &query()).unwrap().unwrap();
        assert!(found.word_synced());
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("GET /lyrics?v=Ugr4KKK_SqY "), "{}", requests[0]);
        assert!(requests[1].contains("isrc=FR8EU2300090") && requests[1].contains("song=Explorer"));
    }

    #[test]
    fn rate_limits_are_reported() {
        let (base, _server) = serve(vec![(429, "{}".into()), (429, "{}".into()), (429, "{}".into())]);
        let err = fetch(&base, &query()).unwrap_err();
        assert!(err.contains("Unison"), "{err}");
    }
}
