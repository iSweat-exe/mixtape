//! Reprise d'un lancement à l'autre : dernière piste jouée, position dans la
//! piste et volume, gardés sur cet appareil.

use std::path::PathBuf;

use mixtape_sync::Track;
use serde::{Deserialize, Serialize};

/// Volume d'un premier lancement.
pub const DEFAULT_VOLUME: f32 = 0.7;

fn default_volume() -> f32 {
    DEFAULT_VOLUME
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resume {
    #[serde(default = "default_volume")]
    pub volume: f32,
    /// Piste en cours (avec titre, artiste et pochette pour l'afficher tout de suite).
    #[serde(default)]
    pub track: Option<Track>,
    #[serde(default)]
    pub position_ms: u64,
}

impl Default for Resume {
    fn default() -> Self {
        Self {
            volume: DEFAULT_VOLUME,
            track: None,
            position_ms: 0,
        }
    }
}

fn default_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("mixtape").join("resume.json"))
}

pub fn load() -> Resume {
    load_from(default_path())
}

fn load_from(path: Option<PathBuf>) -> Resume {
    let mut resume: Resume = path
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if !resume.volume.is_finite() {
        resume.volume = DEFAULT_VOLUME;
    }
    resume.volume = resume.volume.clamp(0.0, 1.0);
    resume
}

pub fn save(resume: &Resume) {
    save_to(default_path(), resume);
}

/// Écrit d'abord un fichier temporaire : jamais de reprise à moitié écrite.
fn save_to(path: Option<PathBuf>, resume: &Resume) {
    let (Some(path), Ok(json)) = (path, serde_json::to_vec(resume)) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("part");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mixtape_core::{ProviderId, TrackRef};

    #[test]
    fn round_trip_and_defaults() {
        let path = std::env::temp_dir().join("mixtape-resume-test.json");
        let _ = std::fs::remove_file(&path);
        assert_eq!(load_from(Some(path.clone())), Resume::default());

        let mut t = TrackRef::new(ProviderId::SoundCloud, "42");
        t.title = Some("Ressac".into());
        t.artwork_url = Some("https://i1.sndcdn.com/a-t500x500.jpg".into());
        let resume = Resume {
            volume: 0.35,
            track: Some(Track(t)),
            position_ms: 83_000,
        };
        save_to(Some(path.clone()), &resume);
        assert_eq!(load_from(Some(path.clone())), resume);

        std::fs::write(&path, br#"{ "volume": 7.0 }"#).unwrap();
        assert_eq!(load_from(Some(path.clone())).volume, 1.0, "volume borné");
        let _ = std::fs::remove_file(&path);
    }
}
