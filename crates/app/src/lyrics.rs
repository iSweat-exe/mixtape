//! Paroles des pistes, depuis LRCLIB (base ouverte de paroles synchronisées,
//! sans compte). Synchronisées (format LRC) quand elles existent, sinon le
//! texte seul.

use std::time::Duration;

use serde::Deserialize;

/// Paroles d'une piste.
#[derive(Debug, Clone, PartialEq)]
pub enum Lyrics {
    /// (début en ms, ligne), triées.
    Synced(Vec<(u64, String)>),
    Plain(Vec<String>),
}

#[derive(Debug, Deserialize)]
struct Record {
    #[serde(rename = "syncedLyrics")]
    synced: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain: Option<String>,
    #[serde(default)]
    instrumental: bool,
}

const API: &str = "https://lrclib.net/api";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Cherche les paroles (bloquant : à lancer en arrière-plan). `Ok(None)` :
/// aucune parole connue pour cette piste.
pub fn fetch(title: &str, artist: &str, duration_ms: u64) -> Result<Option<Lyrics>, String> {
    let title = clean_title(title);
    let artist = clean_artist(artist);
    let agent = agent();
    // Correspondance exacte (titre, artiste, durée à 2 s près côté serveur).
    let mut request = agent
        .get(format!("{API}/get"))
        .header("User-Agent", "mixtape/0.1")
        .query("track_name", &title)
        .query("artist_name", &artist);
    if duration_ms > 0 {
        request = request.query("duration", (duration_ms / 1000).to_string());
    }
    let mut response = request.call().map_err(|e| e.to_string())?;
    if response.status() == 200 {
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let record: Record = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if let Some(l) = to_lyrics(record) {
            return Ok(Some(l));
        }
    }
    // Sinon, recherche plus large : premier résultat qui a des paroles.
    let mut response = agent
        .get(format!("{API}/search"))
        .header("User-Agent", "mixtape/0.1")
        .query("track_name", &title)
        .query("artist_name", &artist)
        .call()
        .map_err(|e| e.to_string())?;
    if response.status() != 200 {
        return Err(format!("LRCLIB : HTTP {}", response.status()));
    }
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let records: Vec<Record> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let synced = records
        .iter()
        .position(|r| r.synced.as_deref().is_some_and(|s| !s.trim().is_empty()));
    let pick = synced.or_else(|| {
        records
            .iter()
            .position(|r| r.plain.as_deref().is_some_and(|s| !s.trim().is_empty()))
    });
    Ok(pick
        .and_then(|i| records.into_iter().nth(i))
        .and_then(to_lyrics))
}

fn to_lyrics(r: Record) -> Option<Lyrics> {
    if r.instrumental {
        return None;
    }
    if let Some(synced) = r.synced.as_deref() {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Some(Lyrics::Synced(lines));
        }
    }
    let plain: Vec<String> = r.plain?.lines().map(str::trim).map(str::to_owned).collect();
    (!plain.iter().all(String::is_empty)).then_some(Lyrics::Plain(plain))
}

/// Lignes « [mm:ss.xx] texte » ; plusieurs horodatages par ligne acceptés,
/// lignes vides gardées comme respirations.
pub fn parse_lrc(text: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            let Some(ms) = parse_stamp(&stripped[..end]) else {
                break;
            };
            stamps.push(ms);
            rest = stripped[end + 1..].trim_start();
        }
        for ms in stamps {
            out.push((ms, rest.trim().to_owned()));
        }
    }
    out.sort_by_key(|(ms, _)| *ms);
    // Une ligne vide en fin de chanson n'apporte rien.
    while out.last().is_some_and(|(_, l)| l.is_empty()) {
        out.pop();
    }
    out
}

fn parse_stamp(s: &str) -> Option<u64> {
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

/// Retire ce que YouTube ajoute aux titres (« (Official Video) », « [Lyrics] »…).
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

/// « Daft Punk - Topic » → « Daft Punk » ; premier artiste d'une liste.
pub fn clean_artist(artist: &str) -> String {
    let a = artist.trim().trim_end_matches(" - Topic");
    a.split([',', '&']).next().unwrap_or(a).trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn lrc() {
        let l = parse_lrc("[00:12.30] Bonjour\n[ar:x]\n[01:02.5][01:30.00]Refrain\n[00:00.00]\n");
        assert_eq!(
            l,
            vec![
                (0, String::new()),
                (12_300, "Bonjour".into()),
                (62_500, "Refrain".into()),
                (90_000, "Refrain".into()),
            ]
        );
    }

    #[test]
    fn titles() {
        assert_eq!(clean_title("Get Lucky (Official Video) [HD]"), "Get Lucky");
        assert_eq!(
            clean_title("One More Time (Radio Edit)"),
            "One More Time (Radio Edit)"
        );
        assert_eq!(clean_artist("Daft Punk - Topic"), "Daft Punk");
        assert_eq!(clean_artist("Angèle, Roméo Elvis"), "Angèle");
    }
}
