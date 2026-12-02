//! Paroles des pistes : synchronisées **mot par mot** quand une source les a,
//! sinon ligne par ligne, sinon le texte seul.
//!
//! Sources, de la plus fine à la plus simple :
//!
//! - **Unison** (`unison.rs`) : paroles communautaires, TTML mot par mot
//!   (`richsync`), LRC ou texte. Elle exige une attribution (« Lyrics from Unison ·
//!   submitted by … »), portée par [`Credit::Unison`].
//! - **LRCLIB** (`lrclib.rs`) : fichier Lyricsfile YAML (mots horodatés) quand il
//!   existe, sinon LRC ligne par ligne, sinon texte.
//!
//! Les formats se lisent dans `lyricsfile.rs` (YAML), `ttml.rs` (XML) et `lrc.rs`
//! (LRC, y compris le LRC « enrichi » `<mm:ss.xx>` mot par mot). Les résultats sont
//! gardés sur disque (`cache.rs`) : une piste déjà vue ne refait aucune requête.

mod cache;
mod http;
mod lrc;
mod lrclib;
mod lyricsfile;
#[cfg(test)]
mod testutil;
mod ttml;
mod unison;

use serde::{Deserialize, Serialize};

/// Un mot, avec ses instants en millisecondes depuis le début de la piste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    /// Texte du mot, espace finale comprise (de quoi reconstituer la ligne).
    pub text: String,
    pub start_ms: u64,
    /// Fin du mot. Toujours renseignée après [`finalize`].
    pub end_ms: Option<u64>,
}

impl Word {
    pub fn end(&self) -> u64 {
        self.end_ms.unwrap_or(self.start_ms).max(self.start_ms)
    }

    /// Avancement du mot à `position_ms`, de 0 (pas commencé) à 1 (fini).
    pub fn progress(&self, position_ms: u64) -> f32 {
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

/// Une ligne synchronisée. `words` vide : synchronisation par ligne seulement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub text: String,
    #[serde(default)]
    pub words: Vec<Word>,
}

/// Contenu des paroles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// Lignes triées par début. Mot par mot si les lignes ont des `words`.
    Synced(Vec<Line>),
    /// Texte non synchronisé.
    Plain(Vec<String>),
}

/// Celui qui a proposé les paroles chez Unison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Submitter {
    pub name: String,
    pub key_id: String,
}

/// D'où viennent les paroles, et qui citer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Credit {
    /// Rien à citer (paroles locales ou de démonstration).
    None,
    Lrclib,
    Unison {
        video_id: Option<String>,
        submitter: Option<Submitter>,
    },
}

/// Paroles d'une piste, avec leur source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    pub body: Body,
    pub credit: Credit,
}

impl Lyrics {
    pub fn synced(lines: Vec<Line>, credit: Credit) -> Self {
        Self {
            body: Body::Synced(lines),
            credit,
        }
    }

    /// Les mots sont-ils horodatés ?
    pub fn word_synced(&self) -> bool {
        match &self.body {
            Body::Synced(lines) => lines.iter().any(|l| !l.words.is_empty()),
            Body::Plain(_) => false,
        }
    }

    /// Finesse de la synchronisation : mot par mot > ligne > texte seul.
    fn rank(&self) -> u8 {
        match &self.body {
            Body::Synced(_) if self.word_synced() => 3,
            Body::Synced(_) => 2,
            Body::Plain(_) => 1,
        }
    }
}

/// Ce qu'on sait de la piste pour trouver ses paroles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    /// Identifiant YouTube de la piste (recherche la plus sûre chez Unison).
    pub video_id: Option<String>,
    pub isrc: Option<String>,
}

impl Query {
    /// Titre et artiste débarrassés de ce que YouTube y ajoute.
    fn cleaned(&self) -> Self {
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

/// Cherche les paroles (bloquant : à lancer en arrière-plan). `Ok(None)` : aucune
/// parole connue pour cette piste. Hors ligne : le disque seulement.
pub fn fetch(query: &Query, offline: bool) -> Result<Option<Lyrics>, String> {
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
    let unison = unison::fetch(unison_base, &q);
    // Mot par mot chez Unison : on ne cherche pas mieux.
    if let Ok(Some(found)) = &unison
        && found.word_synced()
    {
        cache::store(cache_dir, &q, Some(found));
        return Ok(Some(found.clone()));
    }
    let lrclib = lrclib::fetch(lrclib_base, &q);
    let both_answered = unison.is_ok() && lrclib.is_ok();
    let result = pick(unison, lrclib)?;
    // Une absence n'est mémorisée que si les deux sources ont répondu.
    if result.is_some() || both_answered {
        cache::store(cache_dir, &q, result.as_ref());
    }
    Ok(result)
}

/// La meilleure des deux réponses ; à égalité, LRCLIB (durée vérifiée côté serveur).
/// Une source en panne ne compte que si l'autre n'a rien.
fn pick(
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

/// Termine des lignes lues : tri par début, fins manquantes déduites (le début
/// du mot ou de la ligne suivante), lignes vides finales retirées.
pub(crate) fn finalize(lines: &mut Vec<Line>) {
    lines.sort_by_key(|l| l.start_ms);
    let starts: Vec<u64> = lines.iter().map(|l| l.start_ms).collect();
    for (i, line) in lines.iter_mut().enumerate() {
        let next_line = starts.get(i + 1).copied();
        let line_end = line
            .end_ms
            .or_else(|| line.words.last().and_then(|w| w.end_ms))
            .or(next_line);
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
    while lines
        .last()
        .is_some_and(|l| l.text.is_empty() && l.words.is_empty())
    {
        lines.pop();
    }
}

/// Texte seul : lignes nettoyées, `None` s'il n'y a rien à lire.
pub(crate) fn plain_lines(text: &str) -> Option<Vec<String>> {
    let lines: Vec<String> = text.lines().map(str::trim).map(str::to_owned).collect();
    (!lines.iter().all(String::is_empty)).then_some(lines)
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

/// Lien vers la page Unison d'une piste (attribution).
pub fn unison_song_url(video_id: &str) -> String {
    format!(
        "https://unison.betterlyrics.org/song/{}",
        mixtape_provider::percent_encode(video_id)
    )
}

/// Lien vers la page Unison de celui qui a proposé les paroles (attribution).
pub fn unison_curator_url(key_id: &str) -> String {
    format!(
        "https://unison.betterlyrics.org/curator/{}",
        mixtape_provider::percent_encode(key_id)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u64, text: &str) -> Line {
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
        assert_eq!(
            clean_title("One More Time (Radio Edit)"),
            "One More Time (Radio Edit)"
        );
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
                    Word {
                        text: "b ".into(),
                        start_ms: 5_000,
                        end_ms: None,
                    },
                    Word {
                        text: "c".into(),
                        start_ms: 5_500,
                        end_ms: None,
                    },
                ],
            },
            line(1_000, "a"),
            line(9_000, ""),
        ];
        finalize(&mut lines);
        // Trié, ligne vide finale retirée.
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "a");
        assert_eq!(lines[0].end_ms, Some(5_000));
        let words = &lines[1].words;
        assert_eq!(words[0].end_ms, Some(5_500), "fin = début du mot suivant");
        // La ligne vide qui suit marque la fin du chant : le dernier mot s'y arrête.
        assert_eq!(words[1].end_ms, Some(9_000));
    }

    #[test]
    fn finalize_guesses_a_last_word_with_nothing_after_it() {
        let mut lines = vec![Line {
            start_ms: 1_000,
            end_ms: None,
            text: "a".into(),
            words: vec![Word {
                text: "a".into(),
                start_ms: 1_000,
                end_ms: None,
            }],
        }];
        finalize(&mut lines);
        assert_eq!(lines[0].words[0].end_ms, Some(1_400));
        assert_eq!(lines[0].end_ms, Some(1_400));
    }

    #[test]
    fn word_progress_is_clamped() {
        let w = Word {
            text: "a".into(),
            start_ms: 1_000,
            end_ms: Some(2_000),
        };
        assert_eq!(w.progress(500), 0.0);
        assert_eq!(w.progress(1_500), 0.5);
        assert_eq!(w.progress(2_500), 1.0);
        let instant = Word {
            text: "b".into(),
            start_ms: 1_000,
            end_ms: Some(1_000),
        };
        assert_eq!(instant.progress(1_001), 1.0, "mot de durée nulle : pas de division par zéro");
    }

    #[test]
    fn the_finer_source_wins_and_a_broken_one_is_forgiven() {
        let words = Lyrics::synced(
            vec![Line {
                words: vec![Word {
                    text: "a".into(),
                    start_ms: 0,
                    end_ms: Some(10),
                }],
                ..line(0, "a")
            }],
            Credit::Unison {
                video_id: None,
                submitter: None,
            },
        );
        let lines = Lyrics::synced(vec![line(0, "a")], Credit::Lrclib);
        let plain = Lyrics {
            body: Body::Plain(vec!["a".into()]),
            credit: Credit::Lrclib,
        };
        assert!(words.word_synced() && !lines.word_synced());
        assert_eq!(
            pick(Ok(Some(words.clone())), Ok(Some(lines.clone()))).unwrap(),
            Some(words)
        );
        // À égalité, LRCLIB.
        let u_lines = Lyrics::synced(
            vec![line(0, "a")],
            Credit::Unison {
                video_id: None,
                submitter: None,
            },
        );
        assert_eq!(
            pick(Ok(Some(u_lines)), Ok(Some(lines.clone()))).unwrap(),
            Some(lines.clone())
        );
        assert_eq!(pick(Ok(Some(plain.clone())), Ok(Some(lines.clone()))).unwrap(), Some(lines));
        assert_eq!(pick(Err("x".into()), Ok(Some(plain.clone()))).unwrap(), Some(plain));
        assert_eq!(pick(Ok(None), Ok(None)).unwrap(), None);
        assert!(pick(Err("x".into()), Ok(None)).is_err());
    }

    /// Contre les vrais services (réseau requis) :
    /// `cargo test -p mixtape live_services -- --ignored --nocapture`.
    #[test]
    #[ignore = "réseau"]
    fn live_services() {
        let q = Query {
            title: "Explorer".into(),
            artist: "Justice".into(),
            album: Some("Hyperdrama".into()),
            duration_ms: 249_000,
            video_id: Some("Ugr4KKK_SqY".into()),
            isrc: None,
        };
        let unison = unison::fetch(unison::BASE, &q).expect("Unison répond").expect("Unison a la piste");
        println!("Unison : mot par mot = {}, crédit = {:?}", unison.word_synced(), unison.credit);
        assert!(unison.word_synced(), "Unison doit donner du mot par mot");
        if let Body::Synced(lines) = &unison.body {
            let first = &lines[0];
            println!("1re ligne : {:?} ({} mots) {}..{:?}", first.text, first.words.len(), first.start_ms, first.end_ms);
            assert!(lines.windows(2).all(|w| w[0].start_ms <= w[1].start_ms));
            assert!(lines.iter().flat_map(|l| &l.words).all(|w| w.end_ms.is_some_and(|e| e >= w.start_ms)));
        }
        let lrclib = lrclib::fetch(lrclib::BASE, &q).expect("LRCLIB répond").expect("LRCLIB a la piste");
        println!("LRCLIB : mot par mot = {}", lrclib.word_synced());
        assert!(lrclib.word_synced(), "LRCLIB doit donner du mot par mot (Lyricsfile)");
        if let Body::Synced(lines) = &lrclib.body {
            println!("1re ligne : {:?} ({} mots)", lines[0].text, lines[0].words.len());
        }
        let none = Query { title: "zzzz introuvable qqqq".into(), artist: "nobody".into(), ..Default::default() };
        println!("inconnue : unison={:?} lrclib={:?}", unison::fetch(unison::BASE, &none).map(|o| o.is_some()), lrclib::fetch(lrclib::BASE, &none).map(|o| o.is_some()));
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
