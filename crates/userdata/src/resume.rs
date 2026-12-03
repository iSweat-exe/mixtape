//! Resume across launches: last played track, position in the track and volume, kept on
//! this device.

use mixtape_platform::{Location, Storage};
use mixtape_share::Track;
use serde::{Deserialize, Serialize};

/// Volume on first launch.
pub const DEFAULT_VOLUME: f32 = 0.7;

fn default_volume() -> f32 {
    DEFAULT_VOLUME
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resume {
    #[serde(default = "default_volume")]
    pub volume: f32,
    /// Current track, with title, artist and artwork so it can be shown immediately.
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

/// The write is atomic (the contract of [`Storage::write`]): never a half-written resume.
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
        t.title = Some("Backwash".into());
        t.artwork_url = Some("https://i1.sndcdn.com/a-t500x500.jpg".into());
        let resume = Resume { volume: 0.35, track: Some(Track(t)), position_ms: 83_000 };
        save_to(&storage, &resume);
        assert_eq!(load_from(&storage), resume);

        storage.write(Location::Data, FILE, br#"{ "volume": 7.0 }"#).unwrap();
        assert_eq!(load_from(&storage).volume, 1.0, "volume is clamped");
    }
}
