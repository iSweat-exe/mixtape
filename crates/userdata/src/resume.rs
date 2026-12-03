//! Reprise d'un lancement à l'autre : dernière piste jouée, position dans la
//! piste et volume, gardés sur cet appareil.

use mixtape_platform::{Location, Storage};
use mixtape_share::Track;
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
        Self { volume: DEFAULT_VOLUME, track: None, position_ms: 0 }
    }
}

const FILE: &str = mixtape_core::layout::names::RESUME;

pub fn load() -> Resume {
    load_from(mixtape_platform::current().storage.as_ref())
}

fn load_from(storage: &dyn Storage) -> Resume {
    let mut resume: Resume = storage
        .read(Location::Data, FILE)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if !resume.volume.is_finite() {
        resume.volume = DEFAULT_VOLUME;
    }
    resume.volume = resume.volume.clamp(0.0, 1.0);
    resume
}

pub fn save(resume: &Resume) {
    save_to(mixtape_platform::current().storage.as_ref(), resume);
}

/// L'écriture est atomique (c'est le contrat de [`Storage::write`]) : jamais de
/// reprise à moitié écrite.
fn save_to(
    storage: &dyn Storage,
    resume: &Resume,
) {
    if let Ok(json) = serde_json::to_vec(resume) {
        let _ = storage.write(Location::Data, FILE, &json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mixtape_core::{ProviderId, TrackRef};

    #[test]
    fn round_trip_and_defaults() {
        let storage = mixtape_platform::MemoryStorage::default();
        assert_eq!(load_from(&storage), Resume::default());

        let mut t = TrackRef::new(ProviderId::SoundCloud, "42");
        t.title = Some("Ressac".into());
        t.artwork_url = Some("https://i1.sndcdn.com/a-t500x500.jpg".into());
        let resume = Resume { volume: 0.35, track: Some(Track(t)), position_ms: 83_000 };
        save_to(&storage, &resume);
        assert_eq!(load_from(&storage), resume);

        storage.write(Location::Data, FILE, br#"{ "volume": 7.0 }"#).unwrap();
        assert_eq!(load_from(&storage).volume, 1.0, "volume borné");
    }
}
