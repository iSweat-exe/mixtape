//! Cache disque des paroles : un fichier JSON par piste dans le dossier de cache
//! de l'application. Une piste déjà vue ne refait aucune requête (limites des
//! services, hors ligne). L'absence de paroles est retenue plus brièvement : une
//! source peut les recevoir plus tard.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Lyrics, Query};

const DAY: u64 = 86_400;
/// Durée de vie de paroles trouvées.
const FOUND_TTL: u64 = 30 * DAY;
/// Durée de vie d'une absence de paroles.
const MISSING_TTL: u64 = DAY;
const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    version: u32,
    /// Secondes depuis l'époque Unix.
    fetched_at: u64,
    /// `None` : aucune parole connue à ce moment.
    lyrics: Option<Lyrics>,
}

/// Dossier du cache (`…/mixtape/lyrics`).
pub fn default_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("mixtape").join("lyrics"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Fichier d'une piste : titre, artiste et durée (par tranches de 5 s, les
/// services ne comptent pas tous la durée pareil).
fn path(dir: &Path, q: &Query) -> PathBuf {
    let key = format!(
        "{}\u{1f}{}\u{1f}{}",
        q.title.to_lowercase(),
        q.artist.to_lowercase(),
        q.duration_ms / 5_000
    );
    let digest = Sha256::digest(key.as_bytes());
    let name: String = digest.iter().take(10).map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{name}.json"))
}

/// Réponse retenue : `Some(None)` = absence connue, `None` = rien en mémoire.
pub fn load(dir: Option<&Path>, q: &Query) -> Option<Option<Lyrics>> {
    load_at(dir?, q, now())
}

fn load_at(dir: &Path, q: &Query, now: u64) -> Option<Option<Lyrics>> {
    let text = std::fs::read_to_string(path(dir, q)).ok()?;
    let entry: Entry = serde_json::from_str(&text).ok()?;
    let ttl = if entry.lyrics.is_some() {
        FOUND_TTL
    } else {
        MISSING_TTL
    };
    (entry.version == VERSION && now.saturating_sub(entry.fetched_at) < ttl)
        .then_some(entry.lyrics)
}

/// Retient la réponse. Un échec d'écriture est sans conséquence : on refera la requête.
pub fn store(dir: Option<&Path>, q: &Query, lyrics: Option<&Lyrics>) {
    if let Some(dir) = dir {
        store_at(dir, q, lyrics, now());
    }
}

fn store_at(dir: &Path, q: &Query, lyrics: Option<&Lyrics>, now: u64) {
    let entry = Entry {
        version: VERSION,
        fetched_at: now,
        lyrics: lyrics.cloned(),
    };
    let Ok(json) = serde_json::to_string(&entry) else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let target = path(dir, q);
    // Écriture complète, puis renommage : jamais de fichier à moitié écrit.
    let partial = target.with_extension("part");
    if std::fs::write(&partial, json).is_ok() && std::fs::rename(&partial, &target).is_err() {
        let _ = std::fs::remove_file(&partial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Body, Credit, Line, Submitter, Word};

    fn query(title: &str) -> Query {
        Query {
            title: title.into(),
            artist: "Artiste".into(),
            duration_ms: 200_000,
            ..Default::default()
        }
    }

    fn lyrics() -> Lyrics {
        Lyrics {
            body: Body::Synced(vec![Line {
                start_ms: 1_000,
                end_ms: Some(2_000),
                text: "Salut".into(),
                words: vec![Word {
                    text: "Salut".into(),
                    start_ms: 1_000,
                    end_ms: Some(2_000),
                }],
            }]),
            credit: Credit::Unison {
                video_id: Some("abc".into()),
                submitter: Some(Submitter {
                    name: "Camille".into(),
                    key_id: "k".into(),
                }),
            },
        }
    }

    #[test]
    fn lyrics_survive_a_round_trip_with_their_credit() {
        let dir = tempfile::tempdir().unwrap();
        let q = query("Titre");
        assert_eq!(load_at(dir.path(), &q, 10), None);
        store_at(dir.path(), &q, Some(&lyrics()), 10);
        assert_eq!(load_at(dir.path(), &q, 20), Some(Some(lyrics())));
        // Un autre titre n'y touche pas.
        assert_eq!(load_at(dir.path(), &query("Autre"), 20), None);
    }

    #[test]
    fn entries_expire_and_absences_expire_sooner() {
        let dir = tempfile::tempdir().unwrap();
        let (found, missing) = (query("A"), query("B"));
        store_at(dir.path(), &found, Some(&lyrics()), 0);
        store_at(dir.path(), &missing, None, 0);
        assert_eq!(load_at(dir.path(), &missing, MISSING_TTL - 1), Some(None));
        assert_eq!(load_at(dir.path(), &missing, MISSING_TTL), None);
        assert!(load_at(dir.path(), &found, MISSING_TTL * 2).is_some());
        assert_eq!(load_at(dir.path(), &found, FOUND_TTL), None);
    }

    #[test]
    fn corrupt_or_foreign_files_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let q = query("C");
        std::fs::write(path(dir.path(), &q), "pas du json").unwrap();
        assert_eq!(load_at(dir.path(), &q, 1), None);
        std::fs::write(
            path(dir.path(), &q),
            r#"{"version":99,"fetched_at":0,"lyrics":null}"#,
        )
        .unwrap();
        assert_eq!(load_at(dir.path(), &q, 1), None, "autre version du format");
    }

    #[test]
    fn durations_within_a_bucket_share_an_entry() {
        let dir = tempfile::tempdir().unwrap();
        let a = Query {
            duration_ms: 200_100,
            ..query("D")
        };
        let b = Query {
            duration_ms: 203_900,
            ..query("D")
        };
        store_at(dir.path(), &a, Some(&lyrics()), 0);
        assert!(load_at(dir.path(), &b, 1).is_some());
    }
}
