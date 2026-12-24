//! Cross-service fallback: finds the equivalent of an unplayable reference (service not
//! signed in, account without Premium, track removed) on another service.
//!
//! 1. By ISRC, if the target accepts that search: a safe match.
//! 2. Otherwise by title, artist and duration (±2 s). An identical title and artist (after
//!    normalization) with a duration within tolerance give a safe match; a merely close
//!    result is "to confirm" by the user.

use crate::{Item, Kind, Provider, Result, TrackMeta, TrackRef};

/// Tolerated duration difference, in milliseconds.
pub const DURATION_TOLERANCE_MS: u32 = 2_000;

/// Candidate track on the target service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub track: TrackRef,
    pub meta: TrackMeta,
}

/// Result of a search for an equivalent.
#[derive(Debug, Clone, PartialEq)]
pub enum Match {
    /// Safe match: can be played without asking.
    Certain(Box<Candidate>),
    /// Possible matches, most likely first: the user confirms.
    Uncertain(Vec<(Candidate, f32)>),
    NotFound,
}

/// Lowercase, without accents or punctuation, words separated by a space.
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

/// Title without the mentions that vary from one service to another: "(feat. X)",
/// "- Remastered 2011" and "[Radio Edit]" stay, but guest credits are removed.
pub fn core_title(title: &str) -> String {
    let mut t = title.to_owned();
    // Parentheses and brackets that only mention guests.
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(start) = t.find(open) {
            let Some(len) = t[start..].find(close) else {
                break;
            };
            let inner = normalize(&t[start + 1..start + len]);
            if inner.starts_with("feat") || inner.starts_with("ft ") || inner.starts_with("with ") {
                t.replace_range(start..=start + len, " ");
            } else {
                // Keep the mention without its delimiters, then move on.
                t.replace_range(start..=start + len, &format!(" {} ", &t[start + 1..start + len]));
            }
        }
    }
    let n = normalize(&t);
    // "Title feat X" without parentheses.
    let n = match n.find(" feat ").or_else(|| n.find(" ft ")) {
        Some(i) => n[..i].to_owned(),
        None => n,
    };
    // "Remastered 2011" and "Remaster" are the same recording.
    n.split(' ')
        .filter(|w| !matches!(*w, "remastered" | "remaster" | "version" | "original"))
        .filter(|w| !(w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit())))
        .collect::<Vec<_>>()
        .join(" ")
}

fn words(s: &str) -> Vec<&str> {
    s.split(' ').filter(|w| !w.is_empty()).collect()
}

/// Proportion of common words (Jaccard index).
fn similarity(
    a: &str,
    b: &str,
) -> f32 {
    let (a, b) = (words(a), words(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a.iter().filter(|w| b.contains(w)).count() as f32;
    common / (a.len() + b.len()) as f32 * 2.0
}

/// Main artist of the reference, present among the candidate's artists (or, for an upload
/// named "Artist - Title", in its title).
fn artist_matches(
    want: &str,
    cand: &[String],
    cand_title: &str,
) -> f32 {
    let want = normalize(want);
    if want.is_empty() {
        return 0.5;
    }
    let cand_all = normalize(&cand.join(" "));
    // First artist of the reference ("A, B" or "A & B").
    let main = normalize(want.split([',', '&']).next().unwrap_or(&want));
    if !main.is_empty() && cand_all.contains(&main) {
        return 1.0;
    }
    if !main.is_empty() && format!(" {} ", normalize(cand_title)).contains(&format!(" {main} ")) {
        return 0.8;
    }
    similarity(&want, &cand_all)
}

/// Score from 0 to 1, and true if the match is safe.
pub fn score(
    want: &TrackRef,
    cand: &TrackMeta,
) -> (f32, bool) {
    if let (Some(a), Some(b)) = (&want.isrc, &cand.isrc)
        && a.eq_ignore_ascii_case(b)
    {
        return (1.0, true);
    }
    let want_title = want.title.as_deref().map(core_title).unwrap_or_default();
    let cand_title = core_title(&cand.title);
    let title = if want_title == cand_title { 1.0 } else { similarity(&want_title, &cand_title) };
    let artist =
        artist_matches(want.artist.as_deref().unwrap_or_default(), &cand.artists, &cand.title);
    let duration = match (want.duration_ms, cand.duration_ms) {
        (Some(a), Some(b)) => {
            let diff = a.abs_diff(b);
            if diff <= DURATION_TOLERANCE_MS {
                1.0
            } else {
                // Decreases to 0 at a 20 s gap.
                (1.0 - (diff - DURATION_TOLERANCE_MS) as f32 / 18_000.0).max(0.0)
            }
        }
        _ => 0.5,
    };
    let s = title * 0.5 + artist * 0.3 + duration * 0.2;
    let certain = title >= 1.0 && artist >= 1.0 && duration >= 1.0;
    (s, certain)
}

/// Score below which a candidate is not even proposed.
const MIN_SCORE: f32 = 0.45;

/// True if the candidate names artists and none has anything to do with the wanted one: the
/// same title by someone else is another song, not worth proposing.
fn other_artist(
    want: &TrackRef,
    cand: &TrackMeta,
) -> bool {
    let wanted = want.artist.as_deref().unwrap_or_default();
    !normalize(wanted).is_empty()
        && !cand.artists.is_empty()
        && artist_matches(wanted, &cand.artists, &cand.title) == 0.0
}

/// Picks among the candidates returned by the target service.
pub fn decide(
    want: &TrackRef,
    candidates: Vec<Candidate>,
) -> Match {
    let mut scored: Vec<(Candidate, f32, bool)> = candidates
        .into_iter()
        .map(|c| {
            let (s, certain) = score(want, &c.meta);
            (c, s, certain)
        })
        .collect();
    // Stable sort: at equal score, the service's order (relevance) wins.
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let Some(i) = scored.iter().position(|(_, _, certain)| *certain) {
        return Match::Certain(Box::new(scored.swap_remove(i).0));
    }
    let options: Vec<(Candidate, f32)> = scored
        .into_iter()
        .filter(|(c, s, _)| *s >= MIN_SCORE && (*s >= 1.0 || !other_artist(want, &c.meta)))
        .take(5)
        .map(|(c, s, _)| (c, s))
        .collect();
    if options.is_empty() { Match::NotFound } else { Match::Uncertain(options) }
}

/// Text query to find the track on another service.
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

/// Finds the equivalent of `want` on `target`.
pub async fn find_equivalent(
    target: &dyn Provider,
    want: &TrackRef,
) -> Result<Match> {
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
    let mut found = tracks(target.search(&query, Kind::Track).await?);
    let first = decide(want, found.clone());
    if matches!(first, Match::Certain(_)) {
        return Ok(first);
    }
    // Not sure yet: ask otherwise, and decide among everything found. A failure here
    // leaves what the first search gave.
    if let Some(reversed) = reversed_query(want)
        && let Ok(items) = target.search(&reversed, Kind::Track).await
    {
        add_new(&mut found, tracks(items));
    }
    if let Ok(items) = target.search_wide(&query).await {
        add_new(&mut found, tracks(items));
    }
    Ok(decide(want, found))
}

/// "Artist title": services do not rank both orders the same way.
fn reversed_query(want: &TrackRef) -> Option<String> {
    let title = want.title.as_deref()?.trim();
    let artist = want.artist.as_deref()?.split([',', '&']).next()?.trim();
    (!title.is_empty() && !artist.is_empty()).then(|| format!("{artist} {title}"))
}

/// Appends the candidates not already there.
fn add_new(
    found: &mut Vec<Candidate>,
    more: Vec<Candidate>,
) {
    for c in more {
        if !found.iter().any(|f| f.track.id == c.track.id) {
            found.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProviderId;

    fn want(
        title: &str,
        artist: &str,
        secs: u32,
    ) -> TrackRef {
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

    fn cand(
        id: &str,
        title: &str,
        artists: &[&str],
        ms: u32,
    ) -> Candidate {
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
        assert_eq!(core_title("Get Lucky (feat. Pharrell Williams & Nile Rodgers)"), "get lucky");
        assert_eq!(core_title("Get Lucky feat. Pharrell"), "get lucky");
        assert_eq!(core_title("Come Together - Remastered 2009"), "come together");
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
        assert!(matches!(m, Match::Uncertain(ref v) if v[0].0.track.id == "edit"), "{m:?}");
    }

    #[test]
    fn isrc_wins_and_unrelated_is_not_found() {
        let mut w = want("A", "B", 100);
        w.isrc = Some("USUM71703861".into());
        let mut c = cand("i", "Something else", &["Other"], 1);
        c.meta.isrc = Some("usum71703861".into());
        assert!(matches!(decide(&w, vec![c]), Match::Certain(_)));

        let w = want("Glass Light", "The Blue Docks", 224);
        let m = decide(&w, vec![cand("z", "Totally Different Song", &["Nobody"], 100_000)]);
        assert_eq!(m, Match::NotFound);
    }

    #[test]
    fn the_same_title_by_someone_else_is_not_proposed() {
        let w = want("Da Funk", "Daft Punk", 328);
        let m = decide(&w, vec![cand("graves", "Da Funk", &["Lee Graves"], 356_000)]);
        assert_eq!(m, Match::NotFound);
    }

    #[test]
    fn an_upload_naming_the_artist_in_its_title_is_proposed() {
        let w = want("Da Funk", "Daft Punk", 328);
        let m = decide(&w, vec![cand("up", "Daft Punk - Da Funk", &["Some Channel"], 329_000)]);
        assert!(matches!(m, Match::Uncertain(ref v) if v[0].0.track.id == "up"), "{m:?}");
    }

    #[test]
    fn a_candidate_without_artists_is_still_proposed() {
        let w = want("Da Funk", "Daft Punk", 328);
        let m = decide(&w, vec![cand("bare", "Da Funk", &[], 328_000)]);
        assert!(matches!(m, Match::Uncertain(_)), "{m:?}");
    }

    #[test]
    fn the_second_query_puts_the_artist_first() {
        let w = want("Da Funk", "Daft Punk & Friends", 328);
        assert_eq!(query_for(&w).as_deref(), Some("Da Funk Daft Punk"));
        assert_eq!(reversed_query(&w).as_deref(), Some("Daft Punk Da Funk"));
    }

    #[test]
    fn candidates_are_not_listed_twice() {
        let mut found = vec![cand("a", "A", &["X"], 1)];
        add_new(&mut found, vec![cand("a", "A", &["X"], 1), cand("b", "B", &["X"], 1)]);
        assert_eq!(found.len(), 2);
    }

    /// A service that answers each query with a fixed list.
    struct Scripted {
        by_query: Vec<(&'static str, Candidate)>,
        wide: Vec<Candidate>,
    }

    fn items(found: Vec<Candidate>) -> Vec<Item> {
        found
            .into_iter()
            .map(|c| Item::Track { track: c.track, meta: c.meta })
            .collect()
    }

    #[async_trait::async_trait]
    impl Provider for Scripted {
        fn id(&self) -> ProviderId {
            ProviderId::YtMusic
        }

        fn capabilities(&self) -> crate::Capabilities {
            crate::Capabilities {
                requires_premium: false,
                requires_login_for_search: false,
                seek: true,
                gapless: false,
                isrc_search: false,
            }
        }

        async fn search(
            &self,
            query: &str,
            _kind: Kind,
        ) -> Result<Vec<Item>> {
            let found = self.by_query.iter().filter(|(q, _)| *q == query);
            Ok(items(found.map(|(_, c)| c.clone()).collect()))
        }

        async fn search_wide(
            &self,
            _query: &str,
        ) -> Result<Vec<Item>> {
            Ok(items(self.wide.clone()))
        }

        async fn resolve(
            &self,
            _track: &TrackRef,
        ) -> Result<TrackMeta> {
            Err(crate::Error::NotFound(String::new()))
        }

        async fn open_stream(
            &self,
            _track: &TrackRef,
        ) -> Result<crate::AudioSource> {
            Err(crate::Error::NotFound(String::new()))
        }

        async fn user_playlists(&self) -> Result<Vec<crate::PlaylistRef>> {
            Ok(Vec::new())
        }
    }

    fn wrong() -> Candidate {
        cand("graves", "Da Funk", &["Lee Graves"], 356_000)
    }

    fn right() -> Candidate {
        cand("daft", "Da Funk", &["Daft Punk"], 329_000)
    }

    fn found_with(service: Scripted) -> Match {
        let w = want("Da Funk", "Daft Punk", 328);
        futures::executor::block_on(find_equivalent(&service, &w)).unwrap()
    }

    #[test]
    fn the_reversed_query_finds_what_the_first_one_missed() {
        let m = found_with(Scripted {
            by_query: vec![("Da Funk Daft Punk", wrong()), ("Daft Punk Da Funk", right())],
            wide: Vec::new(),
        });
        assert!(matches!(m, Match::Certain(ref c) if c.track.id == "daft"), "{m:?}");
    }

    #[test]
    fn the_wide_search_is_the_last_resort() {
        let m = found_with(Scripted {
            by_query: vec![("Da Funk Daft Punk", wrong())],
            wide: vec![right()],
        });
        assert!(matches!(m, Match::Certain(ref c) if c.track.id == "daft"), "{m:?}");
    }

    #[test]
    fn nothing_by_the_right_artist_is_not_found() {
        let m = found_with(Scripted {
            by_query: vec![("Da Funk Daft Punk", wrong())],
            wide: vec![wrong()],
        });
        assert_eq!(m, Match::NotFound);
    }
}
