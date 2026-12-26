//! Local audio files added by the user.

use std::path::{Path, PathBuf};

/// Extensions read by the engine (symphonia). Opus is not decoded yet.
const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "wav", "wave", "m4a", "mp4", "aac", "aif", "aiff", "caf", "mka",
    "webm",
];

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Maximum depth explored under a dropped folder.
const MAX_DEPTH: usize = 8;

/// Audio files at the given paths, folders walked (sorted). Symbolic links in subfolders
/// are not followed, so no loop is possible.
pub fn collect_audio_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_into(paths, 0, &mut out);
    out
}

fn collect_into(
    paths: &[PathBuf],
    depth: usize,
    out: &mut Vec<PathBuf>,
) {
    for path in paths {
        let link = depth > 0 && path.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink());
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
}
