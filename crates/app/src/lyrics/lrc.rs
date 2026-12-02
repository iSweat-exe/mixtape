//! Format LRC : `[mm:ss.xx] texte`, et LRC « enrichi » où chaque mot porte son
//! instant : `[mm:ss.xx] <mm:ss.xx> mot <mm:ss.xx> mot <mm:ss.xx>`.

use super::{Line, Word, finalize};

/// Lit un texte LRC. Plusieurs horodatages par ligne sont acceptés, les lignes
/// vides sont gardées (respirations), `[offset:±ms]` est appliqué. Mot par mot si
/// la ligne a des repères `<mm:ss.xx>`.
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
            let text = words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<String>()
                .trim()
                .to_owned();
            lines.push(Line {
                start_ms: first,
                end_ms: None,
                text,
                words,
            });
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
        // Un décalage positif fait paraître les paroles plus tôt.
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

/// Mots d'une ligne LRC enrichie, `None` si elle n'a aucun repère `<mm:ss.xx>`.
fn enhanced_words(rest: &str, line_start: u64) -> Option<Vec<Word>> {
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
                // Ce repère ouvre le mot suivant et ferme le mot en cours.
                if let Some(last) = words.last_mut()
                    && last.end_ms.is_none()
                {
                    last.end_ms = Some(ms.max(last.start_ms));
                }
                pending = Some(ms);
            }
            Token::Text(text) => {
                if text.trim().is_empty() {
                    // Espace entre deux mots : elle ferme le mot précédent.
                    if let Some(last) = words.last_mut() {
                        last.text.push_str(&text);
                    }
                } else if let Some(start) = pending.take() {
                    // L'espace avant un mot termine le mot précédent.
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
        // `get` : pas de panique si un caractère non ASCII tombe à la coupure.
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
        let l = parse_lrc("[00:12.30] Bonjour\n[ar:x]\n[01:02.5][01:30.00]Refrain\n[00:00.00]\n");
        assert_eq!(
            texts(&l),
            vec![
                (0, ""),
                (12_300, "Bonjour"),
                (62_500, "Refrain"),
                (90_000, "Refrain"),
            ]
        );
        assert!(l.iter().all(|x| x.words.is_empty()));
        assert_eq!(l[1].end_ms, Some(62_500), "fin = début de la ligne suivante");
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
        assert_eq!((w[0].text.as_str(), w[0].start_ms, w[0].end_ms), ("Hello ", 10_000, Some(10_500)));
        assert_eq!((w[1].text.as_str(), w[1].start_ms, w[1].end_ms), ("big ", 10_500, Some(11_000)));
        assert_eq!((w[2].text.as_str(), w[2].start_ms, w[2].end_ms), ("world", 11_000, Some(11_800)));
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
        // Jamais de temps négatif.
        let early = parse_lrc("[offset:+5000]\n[00:01.00]a\n");
        assert_eq!(early[0].start_ms, 0);
    }
}
