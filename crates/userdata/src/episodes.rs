//! Where each podcast episode was left, kept on this device.
//!
//! An episode is a track like any other: nothing in it says that it is one. The ids of those
//! met on podcast pages are remembered, so that music always starts from its beginning.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use mixtape_core::TrackRef;
use serde::{Deserialize, Serialize};

/// Episodes remembered as such; the oldest met are forgotten beyond this many.
const MAX_SEEN: usize = 5_000;
/// Positions kept; the oldest are forgotten beyond this many.
pub const MAX_POINTS: usize = 500;
/// The first seconds are not worth a position: starting over costs nothing. It also leaves
/// out the zero an output reports while it is still moving to where the episode was left.
const MIN_POSITION_MS: u64 = 10_000;
/// Closer to the end than this, the episode is over.
const END_MS: u64 = 30_000;

/// Where an episode was left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    /// Heard to the end: it starts over next time.
    pub done: bool,
    /// When, in milliseconds since the Unix epoch.
    pub at_ms: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    /// The last met at the end.
    seen: Vec<String>,
    points: BTreeMap<String, Point>,
}

#[derive(Debug, Default)]
pub struct Episodes {
    path: Option<PathBuf>,
    file: File,
    known: HashSet<String>,
}

/// How an episode is named here: its service, then its id.
pub fn key(track: &TrackRef) -> String {
    format!("{}:{}", track.provider.as_str(), track.id)
}

impl Episodes {
    pub fn load() -> Self {
        Self::load_from(mixtape_core::layout::episodes_file())
    }

    pub fn load_from(path: Option<PathBuf>) -> Self {
        let file: File = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let known = file.seen.iter().cloned().collect();
        Self { path, file, known }
    }

    /// These tracks are episodes. Saves the file when some were not known.
    pub fn saw<'a>(
        &mut self,
        tracks: impl IntoIterator<Item = &'a TrackRef>,
    ) -> Result<(), String> {
        let before = self.file.seen.len();
        for key in tracks.into_iter().map(key) {
            if self.known.insert(key.clone()) {
                self.file.seen.push(key);
            }
        }
        if self.file.seen.len() == before {
            return Ok(());
        }
        let extra = self.file.seen.len().saturating_sub(MAX_SEEN);
        for old in self.file.seen.drain(..extra) {
            self.known.remove(&old);
        }
        self.save()
    }

    pub fn is_episode(
        &self,
        track: &TrackRef,
    ) -> bool {
        let key = key(track);
        self.known.contains(&key) || self.file.points.contains_key(&key)
    }

    /// Where to start this track: `None` for music and for an episode never heard, zero for
    /// one heard to the end.
    pub fn resume_point(
        &self,
        track: &TrackRef,
    ) -> Option<Duration> {
        let point = self.file.points.get(&key(track))?;
        Some(Duration::from_millis(if point.done { 0 } else { point.position_ms }))
    }

    /// The episode is being heard, there. Does not write the file: see [`Self::save`].
    /// Returns whether something is to be saved.
    pub fn heard(
        &mut self,
        track: &TrackRef,
        position_ms: u64,
        duration_ms: Option<u64>,
        at_ms: u64,
    ) -> bool {
        if position_ms < MIN_POSITION_MS || !self.is_episode(track) {
            return false;
        }
        let done = duration_ms.is_some_and(|d| d > 0 && position_ms.saturating_add(END_MS) >= d);
        self.file
            .points
            .insert(key(track), Point { position_ms, duration_ms, done, at_ms });
        self.trim();
        true
    }

    pub fn points(&self) -> &BTreeMap<String, Point> {
        &self.file.points
    }

    /// Replaces the positions of these episodes, and saves.
    pub fn put(
        &mut self,
        points: impl IntoIterator<Item = (String, Point)>,
    ) -> Result<(), String> {
        self.file.points.extend(points);
        self.trim();
        self.save()
    }

    fn trim(&mut self) {
        while self.file.points.len() > MAX_POINTS {
            let oldest = self.file.points.iter().min_by_key(|(_, p)| p.at_ms);
            let Some(key) = oldest.map(|(key, _)| key.clone()) else { return };
            self.file.points.remove(&key);
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(&self.file).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::ProviderId;

    use super::*;

    const HOUR: u64 = 3_600_000;

    fn track(id: &str) -> TrackRef {
        TrackRef::new(ProviderId::YtMusic, id)
    }

    #[test]
    fn each_episode_keeps_its_own_position_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("episodes.json"));
        let (a, b) = (track("a"), track("b"));
        let mut episodes = Episodes::load_from(path.clone());
        episodes.saw([&a, &b]).unwrap();
        assert!(episodes.heard(&a, 600_000, Some(HOUR), 1));
        assert!(episodes.heard(&b, 60_000, Some(HOUR), 2));
        episodes.save().unwrap();
        let again = Episodes::load_from(path);
        assert_eq!(again.resume_point(&a), Some(Duration::from_secs(600)));
        assert_eq!(again.resume_point(&b), Some(Duration::from_secs(60)));
        assert!(again.is_episode(&a));
    }

    #[test]
    fn music_is_never_resumed() {
        let mut episodes = Episodes::default();
        assert!(!episodes.heard(&track("song"), 60_000, Some(200_000), 1));
        assert_eq!(episodes.resume_point(&track("song")), None);
    }

    #[test]
    fn an_episode_heard_to_the_end_starts_over() {
        let mut episodes = Episodes::default();
        let a = track("a");
        episodes.saw([&a]).unwrap();
        assert!(!episodes.heard(&a, 3_000, Some(HOUR), 1), "barely started");
        assert!(episodes.heard(&a, HOUR - 20_000, Some(HOUR), 2));
        assert_eq!(episodes.resume_point(&a), Some(Duration::ZERO));
        // Heard again: it is resumed again, and its first seconds change nothing.
        assert!(!episodes.heard(&a, 0, Some(HOUR), 3));
        assert!(episodes.heard(&a, 40_000, Some(HOUR), 4));
        assert_eq!(episodes.resume_point(&a), Some(Duration::from_secs(40)));
    }

    #[test]
    fn the_oldest_positions_and_ids_are_forgotten() {
        let mut episodes = Episodes::default();
        let all: Vec<TrackRef> = (0..MAX_SEEN + 2).map(|i| track(&i.to_string())).collect();
        episodes.saw(&all).unwrap();
        assert!(!episodes.is_episode(&all[1]));
        assert!(episodes.is_episode(&all[2]));
        for (i, t) in all.iter().skip(2).take(MAX_POINTS + 1).enumerate() {
            episodes.heard(t, 60_000, None, i as u64);
        }
        assert_eq!(episodes.points().len(), MAX_POINTS);
        assert_eq!(episodes.resume_point(&all[2]), None);
    }
}
