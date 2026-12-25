//! Titles liked in Mixtape (the player core), kept on this device.
//!
//! Titles liked on YouTube Music and Spotify are shown alongside these. Here are the titles
//! liked from the app, whatever the service.

use std::path::PathBuf;

use mixtape_core::TrackRef;
use mixtape_share::Track;

#[derive(Debug, Default)]
pub struct Likes {
    path: Option<PathBuf>,
    /// Most recent first.
    tracks: Vec<TrackRef>,
}

fn default_path() -> Option<PathBuf> {
    mixtape_core::layout::liked_file()
}

impl Likes {
    pub fn load() -> Self {
        Self::load_from(default_path())
    }

    fn load_from(path: Option<PathBuf>) -> Self {
        let tracks = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Vec<Track>>(&b).ok())
            .map(|v| v.into_iter().map(|t| t.0).collect())
            .unwrap_or_default();
        Self { path, tracks }
    }

    pub fn tracks(&self) -> &[TrackRef] {
        &self.tracks
    }

    pub fn contains(
        &self,
        track: &TrackRef,
    ) -> bool {
        self.tracks.iter().any(|t| t.same_track(track))
    }

    /// Likes or unlikes the track; returns the new state and saves it.
    pub fn toggle(
        &mut self,
        track: TrackRef,
    ) -> Result<bool, String> {
        let liked = match self.tracks.iter().position(|t| t.same_track(&track)) {
            Some(i) => {
                self.tracks.remove(i);
                false
            }
            None => {
                self.tracks.insert(0, track);
                true
            }
        };
        self.save()?;
        Ok(liked)
    }

    /// Replaces the whole list, most recent first, and saves it.
    pub fn replace(
        &mut self,
        tracks: Vec<TrackRef>,
    ) -> Result<(), String> {
        self.tracks = tracks;
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let list: Vec<Track> = self.tracks.iter().cloned().map(Track).collect();
        let bytes = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mixtape_core::ProviderId;

    #[test]
    fn likes_toggle_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("liked.json"));
        let mut likes = Likes::load_from(path.clone());
        let mut a = TrackRef::new(ProviderId::YtMusic, "a");
        a.title = Some("A".into());
        a.artwork_url = Some("https://i.ytimg.com/vi/a/hqdefault.jpg".into());
        let b = TrackRef::new(ProviderId::SoundCloud, "b");
        assert_eq!(likes.toggle(a.clone()), Ok(true));
        assert_eq!(likes.toggle(b.clone()), Ok(true));
        // Reloaded from disk: most recent first, metadata kept.
        let again = Likes::load_from(path.clone());
        assert_eq!(again.tracks(), [b.clone(), a.clone()]);
        assert!(again.contains(&a));
        let mut likes = again;
        assert_eq!(likes.toggle(a.clone()), Ok(false));
        assert!(!Likes::load_from(path).contains(&a));
    }
}
