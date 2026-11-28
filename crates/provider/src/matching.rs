//! Repli entre services : retrouver chez un autre service la piste d'une référence
//! injouable (service non connecté, compte non Premium, piste retirée).
//!
//! 1. Par ISRC, si le service cible accepte cette recherche : correspondance sûre.
//! 2. Sinon par titre, artiste et durée (à ±2 s). Un titre et un artiste identiques
//!    (après normalisation) avec une durée dans la tolérance donnent une
//!    correspondance sûre ; un résultat seulement proche est « à confirmer » par
//!    l'utilisateur.

use crate::{Item, Kind, Provider, Result, TrackMeta, TrackRef};

/// Écart de durée toléré.
pub const DURATION_TOLERANCE_MS: u32 = 2_000;

/// Piste candidate chez le service cible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub track: TrackRef,
    pub meta: TrackMeta,
}

/// Résultat d'une recherche d'équivalent.
#[derive(Debug, Clone, PartialEq)]
pub enum Match {
    /// Correspondance sûre : on peut jouer sans demander.
    Certain(Box<Candidate>),
    /// Correspondances possibles, de la plus probable à la moins probable :
    /// l'utilisateur confirme.
    Uncertain(Vec<(Candidate, f32)>),
    NotFound,
}

/// Minuscules, sans accents ni ponctuation, mots séparés par une espace.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = fold_accent(c);
        if c.is_alphanumeric() {
            out.push(c);
        } else if c == '&' {
            out.push_str(" and ");
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold_accent(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Titre sans les mentions qui varient d'un service à l'autre : « (feat. X) »,
/// « - Remastered 2011 », « [Radio Edit] » restent, mais les invités sont retirés.
pub fn core_title(title: &str) -> String {
    let mut t = title.to_owned();
    // Parenthèses et crochets qui ne parlent que d'invités.
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(start) = t.find(open) {
            let Some(len) = t[start..].find(close) else {
                break;
            };
            let inner = normalize(&t[start + 1..start + len]);
            if inner.starts_with("feat") || inner.starts_with("ft ") || inner.starts_with("with ") {
                t.replace_range(start..=start + len, " ");
            } else {
                // On garde la mention, sans ses délimiteurs, et on passe à la suite.
                t.replace_range(
                    start..=start + len,
                    &format!(" {} ", &t[start + 1..start + len]),
                );
            }
        }
    }
    let n = normalize(&t);
    // « Titre feat X » sans parenthèses.
    let n = match n.find(" feat ").or_else(|| n.find(" ft ")) {
        Some(i) => n[..i].to_owned(),
        None => n,
    };
    // « Remastered 2011 », « Remaster » : même enregistrement.
    n.split(' ')
        .filter(|w| !matches!(*w, "remastered" | "remaster" | "version" | "original"))
        .filter(|w| !(w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit())))
        .collect::<Vec<_>>()
        .join(" ")
}

fn words(s: &str) -> Vec<&str> {
    s.split(' ').filter(|w| !w.is_empty()).collect()
}

/// Proportion de mots communs (indice de Jaccard).
fn similarity(a: &str, b: &str) -> f32 {
    let (a, b) = (words(a), words(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a.iter().filter(|w| b.contains(w)).count() as f32;
    common / (a.len() + b.len()) as f32 * 2.0
}

/// Artiste principal de la référence présent chez le candidat.
fn artist_matches(want: &str, cand: &[String]) -> f32 {
    let want = normalize(want);
    if want.is_empty() {
        return 0.5;
    }
    let cand_all = normalize(&cand.join(" "));
    // Premier artiste de la référence (« A, B » ou « A & B »).
    let main = normalize(want.split([',', '&']).next().unwrap_or(&want));
    if !main.is_empty() && cand_all.contains(&main) {
        return 1.0;
    }
    similarity(&want, &cand_all)
}

/// Score de 0 à 1 et vrai si la correspondance est sûre.
pub fn score(want: &TrackRef, cand: &TrackMeta) -> (f32, bool) {
    if let (Some(a), Some(b)) = (&want.isrc, &cand.isrc)
        && a.eq_ignore_ascii_case(b)
    {
        return (1.0, true);
    }
    let want_title = want.title.as_deref().map(core_title).unwrap_or_default();
    let cand_title = core_title(&cand.title);
    let title = if want_title == cand_title {
        1.0
    } else {
        similarity(&want_title, &cand_title)
    };
    let artist = artist_matches(want.artist.as_deref().unwrap_or_default(), &cand.artists);
    let duration = match (want.duration_ms, cand.duration_ms) {
        (Some(a), Some(b)) => {
            let diff = a.abs_diff(b);
            if diff <= DURATION_TOLERANCE_MS {
                1.0
            } else {
                // Décroît jusqu'à 0 à 20 s d'écart.
                (1.0 - (diff - DURATION_TOLERANCE_MS) as f32 / 18_000.0).max(0.0)
            }
        }
        _ => 0.5,
    };
    let s = title * 0.5 + artist * 0.3 + duration * 0.2;
    let certain = title >= 1.0 && artist >= 1.0 && duration >= 1.0;
    (s, certain)
}

/// Seuil sous lequel un candidat n'est même pas proposé.
const MIN_SCORE: f32 = 0.45;

/// Choisit parmi les candidats renvoyés par le service cible.
pub fn decide(want: &TrackRef, candidates: Vec<Candidate>) -> Match {
    let mut scored: Vec<(Candidate, f32, bool)> = candidates
        .into_iter()
        .map(|c| {
            let (s, certain) = score(want, &c.meta);
            (c, s, certain)
        })
        .collect();
    // Tri stable : à score égal, l'ordre du service (pertinence) l'emporte.
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let Some(i) = scored.iter().position(|(_, _, certain)| *certain) {
        return Match::Certain(Box::new(scored.swap_remove(i).0));
    }
    let options: Vec<(Candidate, f32)> = scored
        .into_iter()
        .filter(|(_, s, _)| *s >= MIN_SCORE)
        .take(5)
        .map(|(c, s, _)| (c, s))
        .collect();
    if options.is_empty() {
        Match::NotFound
    } else {
        Match::Uncertain(options)
    }
}

/// Requête texte pour retrouver la piste chez un autre service.
pub fn query_for(want: &TrackRef) -> Option<String> {
    let title = want.title.as_deref()?.trim();
    if title.is_empty() {
        return None;
    }
    let artist = want
        .artist
        .as_deref()
        .and_then(|a| a.split([',', '&']).next())
        .unwrap_or_default()
        .trim();
    Some(format!("{title} {artist}").trim().to_owned())
}

fn tracks(items: Vec<Item>) -> Vec<Candidate> {
    items
        .into_iter()
        .filter_map(|i| match i {
            Item::Track { track, meta } => Some(Candidate { track, meta }),
            _ => None,
        })
        .collect()
}

/// Cherche chez `target` l'équivalent de `want`.
pub async fn find_equivalent(target: &dyn Provider, want: &TrackRef) -> Result<Match> {
    if target.capabilities().isrc_search
        && let Some(isrc) = &want.isrc
    {
        let found = tracks(target.search(&format!("isrc:{isrc}"), Kind::Track).await?);
        if let Some(c) = found.into_iter().next() {
            return Ok(Match::Certain(Box::new(c)));
        }
    }
    let Some(query) = query_for(want) else {
        return Ok(Match::NotFound);
    };
    let found = tracks(target.search(&query, Kind::Track).await?);
    Ok(decide(want, found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProviderId;

    fn want(title: &str, artist: &str, secs: u32) -> TrackRef {
        TrackRef {
            provider: ProviderId::Spotify,
            id: "x".into(),
            isrc: None,
            title: Some(title.into()),
            artist: Some(artist.into()),
            duration_ms: Some(secs * 1000),
            artwork_url: None,
        }
    }

    fn cand(id: &str, title: &str, artists: &[&str], ms: u32) -> Candidate {
        Candidate {
            track: TrackRef::new(ProviderId::YtMusic, id),
            meta: TrackMeta {
                title: title.into(),
                artists: artists.iter().map(|s| s.to_string()).collect(),
                duration_ms: Some(ms),
                ..Default::default()
            },
        }
    }

    #[test]
    fn normalizes() {
        assert_eq!(normalize("Été  Indien!"), "ete indien");
        assert_eq!(
            core_title("Get Lucky (feat. Pharrell Williams & Nile Rodgers)"),
            "get lucky"
        );
        assert_eq!(core_title("Get Lucky feat. Pharrell"), "get lucky");
        assert_eq!(
            core_title("Come Together - Remastered 2009"),
            "come together"
        );
        assert_eq!(core_title("Get Lucky (Radio Edit)"), "get lucky radio edit");
    }

    #[test]
    fn exact_title_artist_and_duration_is_certain() {
        let w = want("Get Lucky (feat. Pharrell Williams)", "Daft Punk", 369);
        let m = decide(
            &w,
            vec![
                cand("cover", "Get Lucky (Metal Cover)", &["Leo"], 209_000),
                cand(
                    "ok",
                    "Get Lucky (feat. Pharrell Williams and Nile Rodgers)",
                    &["Daft Punk", "Pharrell Williams"],
                    370_000,
                ),
            ],
        );
        assert!(matches!(m, Match::Certain(c) if c.track.id == "ok"));
    }

    #[test]
    fn duration_outside_tolerance_needs_confirmation() {
        let w = want("Get Lucky", "Daft Punk", 369);
        let m = decide(&w, vec![cand("edit", "Get Lucky", &["Daft Punk"], 365_000)]);
        assert!(
            matches!(m, Match::Uncertain(ref v) if v[0].0.track.id == "edit"),
            "{m:?}"
        );
    }

    #[test]
    fn isrc_wins_and_unrelated_is_not_found() {
        let mut w = want("A", "B", 100);
        w.isrc = Some("USUM71703861".into());
        let mut c = cand("i", "Something else", &["Other"], 1);
        c.meta.isrc = Some("usum71703861".into());
        assert!(matches!(decide(&w, vec![c]), Match::Certain(_)));

        let w = want("Lumière de verre", "Les Quais Bleus", 224);
        let m = decide(
            &w,
            vec![cand("z", "Totally Different Song", &["Nobody"], 100_000)],
        );
        assert_eq!(m, Match::NotFound);
    }
}
