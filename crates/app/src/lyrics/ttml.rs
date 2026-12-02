//! TTML : le format XML des paroles d'Unison (`syncType: richsync`) et d'Apple
//! Music. Chaque `<p>` est une ligne ; ses `<span begin end>` sont les mots.
//!
//! ```xml
//! <tt xmlns="http://www.w3.org/ns/ttml"><body><div>
//!   <p begin="00:10.500" end="00:13.200">
//!     <span begin="00:10.500" end="00:11.000">City</span> <span begin="00:11.000" end="00:13.200">lights</span>
//!   </p>
//! </div></body></tt>
//! ```
//!
//! Deux conventions existent pour les instants des mots : absolus (Apple), ou
//! relatifs au début de la ligne (TTML strict). On les distingue par le premier
//! mot de chaque ligne : avant le début de la ligne, c'est du relatif.
//! Les traductions et translittérations (`x-translation`, `x-roman`) sont ignorées.

use roxmltree::{Document, Node, ParsingOptions};

use super::{Line, Word, finalize};

/// Lit un document TTML. Erreur si le XML est illisible ; liste vide s'il n'a
/// aucune ligne exploitable.
pub fn parse(xml: &str) -> Result<Vec<Line>, String> {
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 500_000,
        ..ParsingOptions::default()
    };
    let doc = Document::parse_with_options(xml, options).map_err(|e| format!("TTML : {e}"))?;
    let mut lines: Vec<Line> = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "p")
        .filter_map(parse_line)
        .collect();
    finalize(&mut lines);
    Ok(lines)
}

fn is_timed_span(node: Node) -> bool {
    node.is_element()
        && node.tag_name().name() == "span"
        && node.attribute("begin").and_then(clock).is_some()
}

/// Mot : un `<span>` minuté qui n'en contient pas d'autre.
fn is_word_span(node: Node) -> bool {
    is_timed_span(node) && !node.descendants().skip(1).any(is_timed_span)
}

/// Traduction ou translittérations : pas des paroles à chanter.
fn is_ignored(node: Node, line: Node) -> bool {
    node.ancestors().take_while(|a| *a != line).any(|a| {
        a.attributes()
            .any(|attr| attr.name() == "role" && matches!(attr.value(), "x-translation" | "x-roman"))
    })
}

fn in_word_span(node: Node, line: Node) -> bool {
    node.ancestors()
        .skip(1)
        .take_while(|a| *a != line)
        .any(is_word_span)
}

fn end_of(node: Node, begin: u64) -> Option<u64> {
    node.attribute("end")
        .and_then(clock)
        .or_else(|| node.attribute("dur").and_then(clock).map(|d| begin + d))
}

fn parse_line(p: Node) -> Option<Line> {
    let p_begin = p.attribute("begin").and_then(clock);
    let mut words: Vec<Word> = Vec::new();
    let mut loose = String::new();
    for node in p.descendants().skip(1) {
        if is_ignored(node, p) {
            continue;
        }
        if node.is_element() {
            if is_word_span(node) {
                let start = node.attribute("begin").and_then(clock)?;
                // `Node::text` d'un élément rend déjà son premier texte : on ne lit que les nœuds texte.
                let text: String = node
                    .descendants()
                    .filter(|n| n.is_text())
                    .filter_map(|n| n.text())
                    .collect();
                if text.trim().is_empty() {
                    // Une espace minutée : elle sépare deux mots.
                    if let Some(last) = words.last_mut() {
                        last.text.push(' ');
                    }
                } else {
                    words.push(Word {
                        text,
                        start_ms: start,
                        end_ms: end_of(node, start),
                    });
                }
            }
        } else if node.is_text() && !in_word_span(node, p) {
            let text = node.text().unwrap_or_default();
            if text.trim().is_empty() {
                // Espace entre deux `<span>` : elle ferme le mot précédent.
                if !text.is_empty()
                    && let Some(last) = words.last_mut()
                    && !last.text.ends_with(char::is_whitespace)
                {
                    last.text.push(' ');
                }
            } else {
                loose.push_str(text);
            }
        }
    }
    if words.is_empty() {
        // Synchronisation par ligne : le texte du `<p>` et son début.
        let start = p_begin?;
        let text = loose.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return None;
        }
        return Some(Line {
            start_ms: start,
            end_ms: end_of(p, start),
            text,
            words,
        });
    }
    // Instants relatifs à la ligne : le premier mot commence avant elle.
    if let Some(base) = p_begin
        && words[0].start_ms < base
    {
        for w in &mut words {
            w.start_ms += base;
            w.end_ms = w.end_ms.map(|e| e + base);
        }
    }
    if let Some(last) = words.last_mut() {
        last.text = last.text.trim_end().to_owned();
    }
    let first = words[0].start_ms;
    let start = p_begin.map_or(first, |b| b.min(first));
    let text = words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<String>()
        .trim()
        .to_owned();
    Some(Line {
        start_ms: start,
        end_ms: end_of(p, start).or_else(|| words.last().and_then(|w| w.end_ms)),
        text,
        words,
    })
}

/// Instant TTML en millisecondes : horloge (`hh:mm:ss.fff`, `mm:ss.fff`), mesure
/// (`1.5s`, `1500ms`, `2m`, `1h`) ou secondes seules (`12.345`, convention Apple).
pub(super) fn clock(value: &str) -> Option<u64> {
    let s = value.trim();
    let number = |v: &str| -> Option<f64> {
        let n: f64 = v.trim().replace(',', ".").parse().ok()?;
        (n.is_finite() && n >= 0.0).then_some(n)
    };
    if let Some(v) = s.strip_suffix("ms") {
        return number(v).map(|n| n.round() as u64);
    }
    if let Some(v) = s.strip_suffix('s') {
        return number(v).map(|n| (n * 1000.0).round() as u64);
    }
    if let Some(v) = s.strip_suffix('m') {
        return number(v).map(|n| (n * 60_000.0).round() as u64);
    }
    if let Some(v) = s.strip_suffix('h') {
        return number(v).map(|n| (n * 3_600_000.0).round() as u64);
    }
    if s.contains(':') {
        let mut parts: Vec<&str> = s.split(':').collect();
        let seconds = number(parts.pop()?)?;
        let mut total = (seconds * 1000.0).round() as u64;
        for (i, part) in parts.iter().rev().enumerate() {
            let n: u64 = part.trim().parse().ok()?;
            total += n * if i == 0 { 60_000 } else { 3_600_000 };
        }
        return (parts.len() <= 2).then_some(total);
    }
    number(s).map(|n| (n * 1000.0).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_formats() {
        assert_eq!(clock("00:01:02.345"), Some(62_345));
        assert_eq!(clock("1:02.5"), Some(62_500));
        assert_eq!(clock("12.345"), Some(12_345));
        assert_eq!(clock("1.5s"), Some(1_500));
        assert_eq!(clock("1500ms"), Some(1_500));
        assert_eq!(clock("2m"), Some(120_000));
        assert_eq!(clock("1h"), Some(3_600_000));
        assert_eq!(clock("00:00:01,250"), Some(1_250));
        assert_eq!(clock("abc"), None);
        assert_eq!(clock("-3"), None);
        assert_eq!(clock("1:2:3:4"), None);
        assert_eq!(clock(""), None);
    }

    const ABSOLUTE: &str = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>
<p begin="00:10.500" end="00:13.200"><span begin="00:10.500" end="00:11.000">City</span> <span begin="00:11.000" end="00:11.700">lights</span> <span begin="00:11.700" end="00:13.200">shine</span></p>
<p begin="00:14.000" end="00:15.000"><span begin="00:14.000" end="00:14.500">Plus </span><span begin="00:14.500" end="00:15.000">loin</span></p>
</div></body></tt>"#;

    #[test]
    fn absolute_word_times_with_spaces_between_spans() {
        let lines = parse(ABSOLUTE).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "City lights shine");
        let w = &lines[0].words;
        assert_eq!(w[0].text, "City ", "l'espace entre spans passe au mot précédent");
        assert_eq!((w[0].start_ms, w[0].end_ms), (10_500, Some(11_000)));
        assert_eq!(w[2].text, "shine", "pas d'espace après le dernier mot");
        assert_eq!(lines[0].end_ms, Some(13_200));
        assert_eq!(lines[1].text, "Plus loin");
        assert_eq!(lines[1].words[0].text, "Plus ", "espace déjà dans le span");
    }

    #[test]
    fn relative_word_times_are_shifted_to_the_line() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body><div>
<p begin="20.000" end="22.000"><span begin="0s" end="0.5s">un </span><span begin="0.5s" end="1s">deux</span></p></div></body></tt>"#;
        let lines = parse(xml).unwrap();
        let w = &lines[0].words;
        assert_eq!((w[0].start_ms, w[0].end_ms), (20_000, Some(20_500)));
        assert_eq!((w[1].start_ms, w[1].end_ms), (20_500, Some(21_000)));
        assert_eq!(lines[0].start_ms, 20_000);
    }

    #[test]
    fn translations_and_romanisation_are_not_lyrics() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>
<p begin="1.000" end="3.000"><span begin="1.000" end="2.000">Hola</span> <span begin="2.000" end="3.000">mundo</span>
<span ttm:role="x-translation" xml:lang="en">Hello world</span><span ttm:role="x-roman"><span begin="1.000" end="2.000">ola</span></span></p></div></body></tt>"#;
        let lines = parse(xml).unwrap();
        assert_eq!(lines[0].text, "Hola mundo");
        assert_eq!(lines[0].words.len(), 2);
    }

    #[test]
    fn line_synced_ttml_has_no_words() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body><div>
<p begin="00:05.00">Première   ligne</p><p begin="00:09.00" end="00:12.00">Deuxième</p><p>sans temps</p><p begin="1.0"></p></div></body></tt>"#;
        let lines = parse(xml).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Première ligne");
        assert!(lines[0].words.is_empty());
        assert_eq!(lines[0].end_ms, Some(9_000));
        assert_eq!(lines[1].end_ms, Some(12_000));
    }

    #[test]
    fn broken_xml_is_an_error_not_a_panic() {
        assert!(parse("<tt><p begin='1'>").is_err());
        assert!(parse("pas du xml").is_err());
        assert!(parse("<tt/>").unwrap().is_empty());
    }

    #[test]
    fn nested_background_vocals_keep_their_words() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>
<p begin="1.000" end="4.000"><span begin="1.000" end="2.000">Main </span><span ttm:role="x-bg"><span begin="2.000" end="3.000">(echo)</span></span></p></div></body></tt>"#;
        let lines = parse(xml).unwrap();
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].text, "Main (echo)");
    }
}
