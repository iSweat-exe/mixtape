//! Sources de paroles sur le réseau et cache sur disque (bureau seulement).
//!
//! Tout est bloquant : à lancer en arrière-plan. Le choix entre les deux sources
//! ([`pick`]) et le nettoyage des requêtes ([`Query::cleaned`]) sont dans la racine
//! du crate, portables ; ici, seulement ce qui parle à `ureq` et au disque.

mod cache;
mod http;
mod lrclib;
#[cfg(test)]
mod testutil;
mod unison;

use crate::{Lyrics, Query, pick};

/// Cherche les paroles (bloquant : à lancer en arrière-plan). `Ok(None)` : aucune
/// parole connue pour cette piste. Hors ligne : le disque seulement.
pub fn fetch(
    query: &Query,
    offline: bool,
) -> Result<Option<Lyrics>, String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    /// Contre les vrais services (réseau requis) :
    /// `cargo test -p mixtape-lyrics live_services -- --ignored --nocapture`.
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
        let unison = unison::fetch(unison::BASE, &q)
            .expect("Unison répond")
            .expect("Unison a la piste");
        println!("Unison : mot par mot = {}, crédit = {:?}", unison.word_synced(), unison.credit);
        assert!(unison.word_synced(), "Unison doit donner du mot par mot");
        if let Body::Synced(lines) = &unison.body {
            let first = &lines[0];
            println!(
                "1re ligne : {:?} ({} mots) {}..{:?}",
                first.text,
                first.words.len(),
                first.start_ms,
                first.end_ms
            );
            assert!(lines.windows(2).all(|w| w[0].start_ms <= w[1].start_ms));
            assert!(
                lines
                    .iter()
                    .flat_map(|l| &l.words)
                    .all(|w| w.end_ms.is_some_and(|e| e >= w.start_ms))
            );
        }
        let lrclib = lrclib::fetch(lrclib::BASE, &q)
            .expect("LRCLIB répond")
            .expect("LRCLIB a la piste");
        println!("LRCLIB : mot par mot = {}", lrclib.word_synced());
        assert!(lrclib.word_synced(), "LRCLIB doit donner du mot par mot (Lyricsfile)");
        if let Body::Synced(lines) = &lrclib.body {
            println!("1re ligne : {:?} ({} mots)", lines[0].text, lines[0].words.len());
        }
        let none = Query {
            title: "zzzz introuvable qqqq".into(),
            artist: "nobody".into(),
            ..Default::default()
        };
        println!(
            "inconnue : unison={:?} lrclib={:?}",
            unison::fetch(unison::BASE, &none).map(|o| o.is_some()),
            lrclib::fetch(lrclib::BASE, &none).map(|o| o.is_some())
        );
    }
}
