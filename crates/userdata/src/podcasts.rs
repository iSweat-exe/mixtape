//! Podcasts followed in Mixtape, kept on this device.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A followed show, as shown in the library without asking the service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    pub id: String,
    pub title: String,
    pub author: String,
    pub image: Option<String>,
}

#[derive(Debug, Default)]
pub struct Podcasts {
    path: Option<PathBuf>,
    /// Most recent first.
    shows: Vec<Show>,
}

impl Podcasts {
    pub fn load() -> Self {
        Self::load_from(mixtape_core::layout::podcasts_file())
    }

    fn load_from(path: Option<PathBuf>) -> Self {
        let shows = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self { path, shows }
    }

    pub fn shows(&self) -> &[Show] {
        &self.shows
    }

    /// Follows the show or stops following it; returns the new state and saves it.
    pub fn toggle(
        &mut self,
        show: Show,
    ) -> Result<bool, String> {
        let before = self.shows.len();
        self.shows.retain(|s| s.id != show.id);
        let follows = self.shows.len() == before;
        if follows {
            self.shows.insert(0, show);
        }
        self.save()?;
        Ok(follows)
    }

    /// Replaces the whole list, most recent first, and saves it.
    pub fn replace(
        &mut self,
        shows: Vec<Show>,
    ) -> Result<(), String> {
        self.shows = shows;
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(&self.shows).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn followed_shows_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("podcasts.json"));
        let show = |id: &str| Show {
            id: id.into(),
            title: id.to_uppercase(),
            author: "Ana".into(),
            image: None,
        };
        let mut podcasts = Podcasts::load_from(path.clone());
        assert_eq!(podcasts.toggle(show("a")), Ok(true));
        assert_eq!(podcasts.toggle(show("b")), Ok(true));
        assert_eq!(Podcasts::load_from(path.clone()).shows(), [show("b"), show("a")]);
        assert_eq!(podcasts.toggle(show("b")), Ok(false));
        assert_eq!(Podcasts::load_from(path).shows(), [show("a")]);
    }
}
