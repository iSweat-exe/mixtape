//! Fichiers audio locaux ajoutés par l'utilisateur (en attendant les services).

use std::path::{Path, PathBuf};
use std::time::Duration;

use mixtape_audio::TrackInfo;
use mixtape_theme::Color;

/// Extensions lues par le moteur (symphonia). Opus n'est pas encore décodé.
const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "wav", "wave", "m4a", "mp4", "aac", "aif", "aiff", "caf", "mka",
    "webm",
];

/// Couleurs des pochettes de remplacement, reprises de la maquette.
const COVER_COLORS: &[u32] = &[
    0xF0A23B, 0xE77B6B, 0x8FB8A8, 0xB9A6E0, 0xE8C25A, 0x9DB7D9, 0xC9A27E,
];

#[derive(Debug, Clone)]
pub struct LocalTrack {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub monogram: String,
    pub color: Color,
}

impl LocalTrack {
    pub fn new(path: PathBuf, info: TrackInfo, unknown_artist: &str) -> Self {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = info.title.filter(|t| !t.trim().is_empty()).unwrap_or(stem);
        let artist = info
            .artist
            .filter(|a| !a.trim().is_empty())
            .unwrap_or_else(|| unknown_artist.to_owned());
        let (monogram, color) = placeholder(&title, &path.to_string_lossy());
        Self {
            path,
            title,
            artist,
            album: info.album.filter(|a| !a.trim().is_empty()),
            duration_ms: info.duration.unwrap_or(Duration::ZERO).as_millis() as u64,
            monogram,
            color,
        }
    }
}

/// Pochette de remplacement : monogramme du titre et couleur stable tirée de `seed`.
pub fn placeholder(title: &str, seed: &str) -> (String, Color) {
    let hash = seed
        .bytes()
        .fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)));
    let rgb = COVER_COLORS[(hash % COVER_COLORS.len() as u64) as usize];
    (
        monogram(title),
        Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
    )
}

/// Deux premières initiales du titre (« Lumière de verre » → « LV »).
pub fn monogram(title: &str) -> String {
    let letters: String = title
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if letters.is_empty() {
        "♪".to_owned()
    } else {
        letters
    }
}

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Fichiers audio parmi `paths`, en parcourant les dossiers (triés par nom).
/// Profondeur maximale explorée sous un dossier déposé.
const MAX_DEPTH: usize = 8;

/// Fichiers audio des chemins donnés, dossiers parcourus (triés). Les liens
/// symboliques des sous-dossiers ne sont pas suivis : pas de boucle possible.
pub fn collect_audio_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_into(paths, 0, &mut out);
    out
}

fn collect_into(paths: &[PathBuf], depth: usize, out: &mut Vec<PathBuf>) {
    for path in paths {
        let link = depth > 0
            && path
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink());
        if path.is_dir() {
            if link || depth >= MAX_DEPTH {
                continue;
            }
            let mut children: Vec<PathBuf> = std::fs::read_dir(path)
                .map(|r| r.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            children.sort();
            collect_into(&children, depth + 1, out);
        } else if is_audio_file(path) {
            out.push(path.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monograms() {
        assert_eq!(monogram("Lumière de verre"), "LD");
        assert_eq!(monogram("ressac"), "R");
        assert_eq!(monogram("  "), "♪");
        assert_eq!(monogram("(live) 04"), "L0");
    }

    #[test]
    fn walks_folders_in_order_within_depth() {
        let dir = tempfile::tempdir().unwrap();
        let mut deep = dir.path().to_path_buf();
        for i in 0..MAX_DEPTH + 2 {
            deep = deep.join(format!("d{i}"));
        }
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("trop-loin.mp3"), b"").unwrap();
        std::fs::write(dir.path().join("b.flac"), b"").unwrap();
        std::fs::write(dir.path().join("a.mp3"), b"").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"").unwrap();
        std::fs::write(dir.path().join("d0").join("c.ogg"), b"").unwrap();
        let names: Vec<String> = collect_audio_files(&[dir.path().to_path_buf()])
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.mp3", "b.flac", "c.ogg"]);
    }

    #[test]
    fn audio_extensions() {
        assert!(is_audio_file(Path::new("a/b/Chanson.MP3")));
        assert!(is_audio_file(Path::new("x.flac")));
        assert!(!is_audio_file(Path::new("pochette.jpg")));
        assert!(!is_audio_file(Path::new("sans-extension")));
    }

    #[test]
    fn title_falls_back_to_file_name() {
        let t = LocalTrack::new(
            PathBuf::from("C:/Musique/Ma chanson.mp3"),
            TrackInfo::default(),
            "Inconnu",
        );
        assert_eq!(t.title, "Ma chanson");
        assert_eq!(t.artist, "Inconnu");
        assert_eq!(t.duration_ms, 0);
    }
}
