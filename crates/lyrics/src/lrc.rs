//! LRC format: `[mm:ss.xx] text`, and enhanced LRC where each word carries its
//! time: `[mm:ss.xx] <mm:ss.xx> word <mm:ss.xx> word <mm:ss.xx>`.

use crate::{Line, Word, finalize};

/// Parses LRC text. Several timestamps per line are accepted, empty lines are kept
/// (breaths), `[offset:±ms]` is applied. Word by word if the line has `<mm:ss.xx>`
/// markers.
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut offset: i64 = 0;
    let mut lines: Vec<Line> = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            let tag = &stripped[..end];
            match parse_stamp(tag) {
                Some(ms) => {
                    stamps.push(ms);
                    rest = stripped[end + 1..].trim_start();
                }
                None => {
                    if let Some(value) = tag.strip_prefix("offset:")
                        && let Ok(n) = value.trim().parse::<i64>()
                    {
                        offset = n;
                    }
                    break;
                }
            }
        }
        let Some(&first) = stamps.first() else {
            continue;
        };
        if let Some(words) = enhanced_words(rest, first) {
            let text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_owned();
            lines.push(Line { start_ms: first, end_ms: None, text, words });
            continue;
        }
        for ms in stamps {
            lines.push(Line {
                start_ms: ms,
                end_ms: None,
                text: rest.trim().to_owned(),
                words: Vec::new(),
            });
        }
    }
    if offset != 0 {
        // A positive offset makes the lyrics appear earlier.
        let shift = |ms: u64| ms.saturating_add_signed(-offset);
        for line in &mut lines {
            line.start_ms = shift(line.start_ms);
            for w in &mut line.words {
                w.start_ms = shift(w.start_ms);
                w.end_ms = w.end_ms.map(shift);
            }
        }
    }
    finalize(&mut lines);
    lines
}

enum Token {
    Stamp(u64),
    Text(String),
}

/// Words of an enhanced LRC line, `None` if it has no `<mm:ss.xx>` marker.
fn enhanced_words(
    rest: &str,
    line_start: u64,
) -> Option<Vec<Word>> {
    let mut tokens = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    while i < rest.len() {
        if rest[i..].starts_with('<')
            && let Some(end) = rest[i..].find('>')
            && let Some(ms) = parse_stamp(&rest[i + 1..i + end])
        {
            if !buf.is_empty() {
                tokens.push(Token::Text(std::mem::take(&mut buf)));
            }
            tokens.push(Token::Stamp(ms));
            i += end + 1;
            continue;
        }
        let Some(c) = rest[i..].chars().next() else {
            break;
        };
        buf.push(c);
        i += c.len_utf8();
    }
    if !buf.is_empty() {
        tokens.push(Token::Text(buf));
    }
    if !tokens.iter().any(|t| matches!(t, Token::Stamp(_))) {
        return None;
    }
    let mut words: Vec<Word> = Vec::new();
    let mut pending: Option<u64> = None;
    for token in tokens {
        match token {
            Token::Stamp(ms) => {
                // This marker opens the next word and closes the current one.
                if let Some(last) = words.last_mut()
                    && last.end_ms.is_none()
                {
                    last.end_ms = Some(ms.max(last.start_ms));
                }
                pending = Some(ms);
            }
            Token::Text(text) => {
                if text.trim().is_empty() {
                    // Space between two words: it closes the previous word.
                    if let Some(last) = words.last_mut() {
                        last.text.push_str(&text);
                    }
                } else if let Some(start) = pending.take() {
                    // The space before a word ends the previous word.
                    if text.starts_with(char::is_whitespace)
                        && let Some(last) = words.last_mut()
                        && !last.text.ends_with(char::is_whitespace)
                    {
                        last.text.push(' ');
                    }
                    words.push(Word {
                        text: text.trim_start().to_owned(),
                        start_ms: start,
                        end_ms: None,
                    });
                } else if let Some(last) = words.last_mut() {
                    last.text.push_str(&text);
                } else {
                    words.push(Word {
                        text: text.trim_start().to_owned(),
                        start_ms: line_start,
                        end_ms: None,
                    });
                }
            }
        }
    }
    if let Some(last) = words.last_mut() {
        last.text = last.text.trim_end().to_owned();
    }
    (!words.is_empty()).then_some(words)
}

pub(super) fn parse_stamp(s: &str) -> Option<u64> {
    let (m, rest) = s.split_once(':')?;
    let minutes: u64 = m.trim().parse().ok()?;
    let (sec, frac) = rest.split_once(['.', ':']).unwrap_or((rest, "0"));
    let seconds: u64 = sec.trim().parse().ok()?;
    let frac_digits = frac.trim();
    let frac_ms: u64 = match frac_digits.len() {
        0 => 0,
        1 => frac_digits.parse::<u64>().ok()? * 100,
        2 => frac_digits.parse::<u64>().ok()? * 10,
        // `get`: no panic if a non-ASCII character falls at the cut.
        _ => frac_digits.get(..3)?.parse().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1000 + frac_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[Line]) -> Vec<(u64, &str)> {
        lines.iter().map(|l| (l.start_ms, l.text.as_str())).collect()
    }

    #[test]
    fn odd_timestamps_are_rejected_not_panicking() {
        assert_eq!(parse_stamp("01:02.5"), Some(62_500));
        assert_eq!(parse_stamp("01:02.50"), Some(62_500));
        assert_eq!(parse_stamp("01:02.5004"), Some(62_500));
        assert_eq!(parse_stamp("01:02"), Some(62_000));
        assert_eq!(parse_stamp("1é:02"), None);
        assert_eq!(parse_stamp("01:02.1é3"), None);
        assert_eq!(parse_stamp("01:02.éé"), None);
        assert_eq!(parse_stamp("ab"), None);
    }

    #[test]
    fn line_by_line() {
        let l = parse_lrc("[00:12.30] Hello\n[ar:x]\n[01:02.5][01:30.00]Chorus\n[00:00.00]\n");
        assert_eq!(
            texts(&l),
            vec![(0, ""), (12_300, "Hello"), (62_500, "Chorus"), (90_000, "Chorus"),]
        );
        assert!(l.iter().all(|x| x.words.is_empty()));
        assert_eq!(l[1].end_ms, Some(62_500), "end = start of the next line");
    }

    #[test]
    fn enhanced_lrc_gives_word_timings() {
        let l = parse_lrc(
            "[00:10.00] <00:10.00> Hello <00:10.50> big <00:11.00> world <00:11.80>\n[00:13.00]Next line\n",
        );
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].text, "Hello big world");
        let w = &l[0].words;
        assert_eq!(w.len(), 3);
        assert_eq!(
            (w[0].text.as_str(), w[0].start_ms, w[0].end_ms),
            ("Hello ", 10_000, Some(10_500))
        );
        assert_eq!(
            (w[1].text.as_str(), w[1].start_ms, w[1].end_ms),
            ("big ", 10_500, Some(11_000))
        );
        assert_eq!(
            (w[2].text.as_str(), w[2].start_ms, w[2].end_ms),
            ("world", 11_000, Some(11_800))
        );
        assert_eq!(l[0].end_ms, Some(11_800));
        assert!(l[1].words.is_empty());
    }

    #[test]
    fn enhanced_lrc_without_a_closing_stamp_ends_at_the_next_line() {
        let l = parse_lrc("[00:01.00]<00:01.00>a <00:01.40>b\n[00:03.00]<00:03.00>c\n");
        let w = &l[0].words;
        assert_eq!(w[1].end_ms, Some(3_000));
        assert_eq!(l[0].end_ms, Some(3_000));
    }

    #[test]
    fn offset_tag_shifts_every_time() {
        let l = parse_lrc("[offset:+500]\n[00:10.00]a\n[00:20.00]<00:20.00>b<00:20.50>\n");
        assert_eq!(l[0].start_ms, 9_500);
        assert_eq!(l[1].start_ms, 19_500);
        assert_eq!(l[1].words[0].start_ms, 19_500);
        // Never negative times.
        let early = parse_lrc("[offset:+5000]\n[00:01.00]a\n");
        assert_eq!(early[0].start_ms, 0);
    }
}
