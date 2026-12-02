//! Lyricsfile 1.0 : le fichier YAML de LRCLIB, qui horodate chaque mot.
//!
//! Spécification (brouillon) : <https://github.com/tranxuanthang/lyricsfile>.
//! Tous les instants sont des entiers en millisecondes depuis le début de la piste ;
//! l'espace entre deux mots termine le texte du premier.
//!
//! ```yaml
//! version: '1.0'
//! metadata: { title: Night Drive, artist: Sample Artist, duration_ms: 185000 }
//! lines:
//!   - text: City lights
//!     start_ms: 10500
//!     end_ms: 13200
//!     words:
//!       - { text: 'City ', start_ms: 10500, end_ms: 11000 }
//!       - { text: 'lights', start_ms: 11000, end_ms: 13200 }
//! plain: |
//!   City lights
//! ```

use serde::Deserialize;

use super::{Body, Line, Word, finalize, plain_lines};

#[derive(Debug, Deserialize)]
struct File {
    version: String,
    #[serde(default)]
    metadata: Metadata,
    #[serde(default)]
    lines: Vec<RawLine>,
    plain: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    instrumental: bool,
}

#[derive(Debug, Deserialize)]
struct RawLine {
    text: String,
    start_ms: i64,
    end_ms: Option<i64>,
    #[serde(default)]
    words: Vec<RawWord>,
}

#[derive(Debug, Deserialize)]
struct RawWord {
    text: String,
    start_ms: i64,
    end_ms: Option<i64>,
}

/// Instant valide : jamais négatif.
fn ms(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

/// Lit un Lyricsfile. `Ok(None)` : piste instrumentale ou fichier sans paroles.
/// Une version autre que « 1.0 » est refusée plutôt que lue de travers.
pub fn parse(yaml: &str) -> Result<Option<Body>, String> {
    let file: File = serde_yaml_ng::from_str(yaml).map_err(|e| format!("Lyricsfile : {e}"))?;
    if file.version.trim() != "1.0" {
        return Err(format!("Lyricsfile : version {} non prise en charge", file.version));
    }
    if file.metadata.instrumental {
        return Ok(None);
    }
    let mut lines: Vec<Line> = file
        .lines
        .into_iter()
        .map(|l| Line {
            start_ms: ms(l.start_ms),
            end_ms: l.end_ms.map(ms),
            text: l.text.trim().to_owned(),
            words: l
                .words
                .into_iter()
                .filter(|w| !w.text.is_empty())
                .map(|w| Word {
                    text: w.text,
                    start_ms: ms(w.start_ms),
                    end_ms: w.end_ms.map(ms),
                })
                .collect(),
        })
        .collect();
    if !lines.is_empty() {
        finalize(&mut lines);
        return Ok(Some(Body::Synced(lines)));
    }
    Ok(file.plain.as_deref().and_then(plain_lines).map(Body::Plain))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "version: '1.0'
metadata:
  title: 'Night Drive'
  artist: 'Sample Artist'
  duration_ms: 185000
lines:
  - text: 'City lights are calling me'
    start_ms: 10500
    end_ms: 13200
    words:
      - text: 'City '
        start_ms: 10500
        end_ms: 11000
      - text: 'lights '
        start_ms: 11000
      - text: 'are '
        start_ms: 11700
        end_ms: 12000
      - text: 'calling '
        start_ms: 12000
        end_ms: 12600
      - text: 'me'
        start_ms: 12600
        end_ms: 13200
  - text: 'Take me home'
    start_ms: 13600
    end_ms: 15400
plain: |
  City lights are calling me
  Take me home
";

    #[test]
    fn reads_word_timings() {
        let Some(Body::Synced(lines)) = parse(WORDS).unwrap() else {
            panic!("paroles synchronisées attendues");
        };
        assert_eq!(lines.len(), 2);
        let first = &lines[0];
        assert_eq!(first.text, "City lights are calling me");
        assert_eq!(first.words.len(), 5);
        assert_eq!(first.words[0].text, "City ", "l'espace reste au mot");
        assert_eq!(first.words[1].end_ms, Some(11_700), "fin manquante : mot suivant");
        assert_eq!(first.end_ms, Some(13_200));
        assert!(lines[1].words.is_empty(), "ligne sans mots : par ligne");
        let joined: String = first.words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(joined, first.text);
    }

    #[test]
    fn plain_only_and_instrumental() {
        let plain = "version: '1.0'\nmetadata: {title: a, artist: b}\nplain: |\n  un\n  deux\n";
        assert_eq!(
            parse(plain).unwrap(),
            Some(Body::Plain(vec!["un".into(), "deux".into()]))
        );
        let instrumental =
            "version: '1.0'\nmetadata: {title: a, artist: b, instrumental: true}\nlines: []\n";
        assert_eq!(parse(instrumental).unwrap(), None);
        assert_eq!(parse("version: '1.0'\nmetadata: {title: a, artist: b}\n").unwrap(), None);
    }

    #[test]
    fn unknown_versions_and_garbage_are_errors() {
        assert!(parse("version: '2.0'\nmetadata: {title: a, artist: b}\n").is_err());
        assert!(parse("pas du yaml: [").is_err());
        assert!(parse("lines: []").is_err(), "version obligatoire");
    }

    #[test]
    fn unquoted_version_and_negative_times_are_tolerated() {
        let y = "version: 1.0\nmetadata: {title: a, artist: b}\nlines:\n  - {text: x, start_ms: -5}\n";
        let Some(Body::Synced(lines)) = parse(y).unwrap() else {
            panic!("lignes attendues");
        };
        assert_eq!(lines[0].start_ms, 0);
    }
}
