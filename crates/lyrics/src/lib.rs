//! Track lyrics: synced **word by word** when a source has it, otherwise line by
//! line, otherwise plain text.
//!
//! Sources, finest first:
//!
//! - **Unison** (`unison.rs`): community lyrics, TTML word by word
//!   (`richsync`), LRC or text. It requires attribution (`Lyrics from Unison ·
//!   submitted by ...`), carried by [`Credit::Unison`].
//! - **LRCLIB** (`lrclib.rs`): Lyricsfile YAML (timestamped words) when it exists,
//!   otherwise LRC line by line, otherwise text.
//!
//! Formats are read in `lyricsfile.rs` (YAML), `ttml.rs` (XML) and `lrc.rs`
//! (LRC, including enhanced `<mm:ss.xx>` word-level LRC).
//!
//! # Portable and desktop
//!
//! The model ([`Lyrics`], [`Line`], [`Word`]...) and the format readers touch
//! neither the network nor the disk: they compile for the browser. The `net`
//! module (blocking `ureq` requests, on-disk cache) only exists on desktop for
//! now; [`fetch`] lives there. For the web it will need rewriting on the `Http`
//! and `Storage` traits of `mixtape-platform`, reusing [`pick`] and
//! [`Query::cleaned`].

pub mod lrc;
pub mod lyricsfile;
pub mod ttml;

#[cfg(not(target_family = "wasm"))]
mod net;
#[cfg(not(target_family = "wasm"))]
pub use net::fetch;

use serde::{Deserialize, Serialize};

/// A word, with its times in milliseconds from the start of the track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    /// Word text, including its trailing space (to rebuild the line).
    pub text: String,
    pub start_ms: u64,
    /// End of the word. Always set after [`finalize`].
    pub end_ms: Option<u64>,
}

impl Word {
    pub fn end(&self) -> u64 {
        self.end_ms.unwrap_or(self.start_ms).max(self.start_ms)
    }

    /// Progress of the word at `position_ms`, from 0 (not started) to 1 (finished).
    pub fn progress(
        &self,
        position_ms: u64,
    ) -> f32 {
        if position_ms <= self.start_ms {
            return 0.0;
        }
        let end = self.end();
        if position_ms >= end {
            return 1.0;
        }
        (position_ms - self.start_ms) as f32 / (end - self.start_ms) as f32
    }
}

/// A synced line. Empty `words`: line-level sync only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub text: String,
    #[serde(default)]
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// Lines sorted by start. Word by word if the lines have `words`.
    Synced(Vec<Line>),
    /// Unsynchronized text.
    Plain(Vec<String>),
}

/// Who submitted the lyrics to Unison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Submitter {
    pub name: String,
    pub key_id: String,
}

/// Where the lyrics come from, and whom to credit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Credit {
    /// Nothing to credit (local or demo lyrics).
    None,
    Lrclib,
    Unison {
        video_id: Option<String>,
        submitter: Option<Submitter>,
    },
}

/// A track's lyrics, with their source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    pub body: Body,
    pub credit: Credit,
}

impl Lyrics {
    pub fn synced(
        lines: Vec<Line>,
        credit: Credit,
    ) -> Self {
        Self { body: Body::Synced(lines), credit }
    }

    /// Are the words timestamped?
    pub fn word_synced(&self) -> bool {
        match &self.body {
            Body::Synced(lines) => lines.iter().any(|l| !l.words.is_empty()),
            Body::Plain(_) => false,
        }
    }

    /// Sync granularity: word > line > plain text.
    pub(crate) fn rank(&self) -> u8 {
        match &self.body {
            Body::Synced(_) if self.word_synced() => 3,
            Body::Synced(_) => 2,
            Body::Plain(_) => 1,
        }
    }
}

/// What we know about the track to find its lyrics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    /// YouTube ID of the track (the safest lookup on Unison).
    pub video_id: Option<String>,
    pub isrc: Option<String>,
}

impl Query {
    /// Title and artist stripped of what YouTube adds to them.
    pub fn cleaned(&self) -> Self {
        Self {
            title: clean_title(&self.title),
            artist: clean_artist(&self.artist),
            album: self
                .album
                .as_deref()
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .map(str::to_owned),
            duration_ms: self.duration_ms,
            video_id: self.video_id.clone().filter(|v| !v.is_empty()),
            isrc: self.isrc.clone().filter(|v| !v.is_empty()),
        }
    }
}

/// The better of the two answers; on a tie, LRCLIB (duration checked server-side).
/// A failed source only counts if the other one has nothing.
pub fn pick(
    unison: Result<Option<Lyrics>, String>,
    lrclib: Result<Option<Lyrics>, String>,
) -> Result<Option<Lyrics>, String> {
    match (unison, lrclib) {
        (Ok(Some(u)), Ok(Some(l))) => Ok(Some(if u.rank() > l.rank() { u } else { l })),
        (Ok(Some(found)), _) | (_, Ok(Some(found))) => Ok(Some(found)),
        (Ok(None), Ok(None)) => Ok(None),
        (Err(e), _) | (_, Err(e)) => Err(e),
    }
}

/// Finishes parsed lines: sort by start, infer missing ends (the start of the next
/// word or line), drop trailing empty lines.
pub(crate) fn finalize(lines: &mut Vec<Line>) {
    lines.sort_by_key(|l| l.start_ms);
    let starts: Vec<u64> = lines.iter().map(|l| l.start_ms).collect();
    for (i, line) in lines.iter_mut().enumerate() {
        let next_line = starts.get(i + 1).copied();
        let line_end =
            line.end_ms.or_else(|| line.words.last().and_then(|w| w.end_ms)).or(next_line);
        let word_starts: Vec<u64> = line.words.iter().map(|w| w.start_ms).collect();
        for (k, word) in line.words.iter_mut().enumerate() {
            let end = word
                .end_ms
                .or_else(|| word_starts.get(k + 1).copied())
                .or(line_end)
                .unwrap_or(word.start_ms + 400);
            word.end_ms = Some(end.max(word.start_ms));
        }
        line.end_ms = line
            .end_ms
            .or_else(|| line.words.last().and_then(|w| w.end_ms))
            .or(next_line)
            .map(|e| e.max(line.start_ms));
    }
    while lines.last().is_some_and(|l| l.text.is_empty() && l.words.is_empty()) {
        lines.pop();
    }
}

/// Plain text: cleaned lines, `None` if there is nothing to read.
pub(crate) fn plain_lines(text: &str) -> Option<Vec<String>> {
    let lines: Vec<String> = text.lines().map(str::trim).map(str::to_owned).collect();
    (!lines.iter().all(String::is_empty)).then_some(lines)
}

/// Removes what YouTube adds to titles (`(Official Video)`, `[Lyrics]`...).
pub fn clean_title(title: &str) -> String {
    const NOISE: [&str; 10] = [
        "official",
        "video",
        "audio",
        "lyric",
        "clip",
        "visualizer",
        "hd",
        "4k",
        "remaster",
        "mv",
    ];
    let mut out = String::new();
    let mut depth = 0usize;
    let mut group = String::new();
    for c in title.chars() {
        match c {
            '(' | '[' => {
                if depth == 0 {
                    group.clear();
                }
                depth += 1;
                group.push(c);
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                group.push(c);
                if depth == 0 {
                    let lower = group.to_lowercase();
                    if !NOISE.iter().any(|n| lower.contains(n)) {
                        out.push_str(&group);
                    }
                }
            }
            _ if depth > 0 => group.push(c),
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `Daft Punk - Topic` → `Daft Punk`; first artist of a list.
pub fn clean_artist(artist: &str) -> String {
    let a = artist.trim().trim_end_matches(" - Topic");
    a.split([',', '&']).next().unwrap_or(a).trim().to_owned()
}

/// Link to a track's Unison page (attribution).
pub fn unison_song_url(video_id: &str) -> String {
    format!("https://unison.betterlyrics.org/song/{}", mixtape_platform::percent_encode(video_id))
}

/// Link to the Unison page of whoever submitted the lyrics (attribution).
pub fn unison_curator_url(key_id: &str) -> String {
    format!("https://unison.betterlyrics.org/curator/{}", mixtape_platform::percent_encode(key_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(
        start: u64,
        text: &str,
    ) -> Line {
        Line {
            start_ms: start,
            end_ms: None,
            text: text.into(),
            words: Vec::new(),
        }
    }

    #[test]
    fn titles() {
        assert_eq!(clean_title("Get Lucky (Official Video) [HD]"), "Get Lucky");
        assert_eq!(clean_title("One More Time (Radio Edit)"), "One More Time (Radio Edit)");
        assert_eq!(clean_artist("Daft Punk - Topic"), "Daft Punk");
        assert_eq!(clean_artist("Angèle, Roméo Elvis"), "Angèle");
    }

    #[test]
    fn finalize_fills_missing_ends() {
        let mut lines = vec![
            Line {
                start_ms: 5_000,
                end_ms: None,
                text: "b c".into(),
                words: vec![
                    Word { text: "b ".into(), start_ms: 5_000, end_ms: None },
                    Word { text: "c".into(), start_ms: 5_500, end_ms: None },
                ],
            },
            line(1_000, "a"),
            line(9_000, ""),
        ];
        finalize(&mut lines);
        // Sorted, trailing empty line removed.
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "a");
        assert_eq!(lines[0].end_ms, Some(5_000));
        let words = &lines[1].words;
        assert_eq!(words[0].end_ms, Some(5_500), "end = start of the next word");
        // The empty line after marks the end of the song: the last word stops there.
        assert_eq!(words[1].end_ms, Some(9_000));
    }

    #[test]
    fn finalize_guesses_a_last_word_with_nothing_after_it() {
        let mut lines = vec![Line {
            start_ms: 1_000,
            end_ms: None,
            text: "a".into(),
            words: vec![Word { text: "a".into(), start_ms: 1_000, end_ms: None }],
        }];
        finalize(&mut lines);
        assert_eq!(lines[0].words[0].end_ms, Some(1_400));
        assert_eq!(lines[0].end_ms, Some(1_400));
    }

    #[test]
    fn word_progress_is_clamped() {
        let w = Word { text: "a".into(), start_ms: 1_000, end_ms: Some(2_000) };
        assert_eq!(w.progress(500), 0.0);
        assert_eq!(w.progress(1_500), 0.5);
        assert_eq!(w.progress(2_500), 1.0);
        let instant = Word { text: "b".into(), start_ms: 1_000, end_ms: Some(1_000) };
        assert_eq!(instant.progress(1_001), 1.0, "zero-duration word: no division by zero");
    }

    #[test]
    fn the_finer_source_wins_and_a_broken_one_is_forgiven() {
        let words = Lyrics::synced(
            vec![Line {
                words: vec![Word { text: "a".into(), start_ms: 0, end_ms: Some(10) }],
                ..line(0, "a")
            }],
            Credit::Unison { video_id: None, submitter: None },
        );
        let lines = Lyrics::synced(vec![line(0, "a")], Credit::Lrclib);
        let plain = Lyrics { body: Body::Plain(vec!["a".into()]), credit: Credit::Lrclib };
        assert!(words.word_synced() && !lines.word_synced());
        assert_eq!(pick(Ok(Some(words.clone())), Ok(Some(lines.clone()))).unwrap(), Some(words));
        // On a tie, LRCLIB.
        let u_lines =
            Lyrics::synced(vec![line(0, "a")], Credit::Unison { video_id: None, submitter: None });
        assert_eq!(pick(Ok(Some(u_lines)), Ok(Some(lines.clone()))).unwrap(), Some(lines.clone()));
        assert_eq!(pick(Ok(Some(plain.clone())), Ok(Some(lines.clone()))).unwrap(), Some(lines));
        assert_eq!(pick(Err("x".into()), Ok(Some(plain.clone()))).unwrap(), Some(plain));
        assert_eq!(pick(Ok(None), Ok(None)).unwrap(), None);
        assert!(pick(Err("x".into()), Ok(None)).is_err());
    }

    #[test]
    fn attribution_links_encode_their_ids() {
        assert_eq!(
            unison_song_url("Ugr4KKK_SqY"),
            "https://unison.betterlyrics.org/song/Ugr4KKK_SqY"
        );
        assert_eq!(
            unison_curator_url("a b/c"),
            "https://unison.betterlyrics.org/curator/a%20b%2Fc"
        );
    }
}
