//! Listening history: what was played, when and for how long, kept on this device.
//!
//! A track counts as listened once half of it (or four minutes, whichever comes first) has
//! played, with a floor of 30 seconds: the rule Last.fm uses, so both agree. Entries carry the
//! title and artist themselves, since a local track's identifier only means something until the
//! library is scanned again.

use std::collections::HashMap;
use std::path::PathBuf;

use mixtape_core::TrackRef;
use mixtape_share::Track;
use serde::{Deserialize, Serialize};

/// Oldest entries are dropped beyond this many.
pub const MAX_ENTRIES: usize = 10_000;
/// Shortest listen that counts, in milliseconds.
pub const MIN_LISTEN_MS: u64 = 30_000;
/// A listen counts at the latest after this long, in milliseconds.
pub const MAX_THRESHOLD_MS: u64 = 4 * 60_000;

/// One listened track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listen {
    pub track: Track,
    pub title: String,
    pub artist: String,
    /// When it started, in seconds since the Unix epoch.
    pub at: u64,
    /// How long it was played, in milliseconds.
    pub played_ms: u64,
}

impl Listen {
    pub fn new(
        track: TrackRef,
        title: String,
        artist: String,
        at: u64,
        played_ms: u64,
    ) -> Self {
        Self { track: Track(track), title, artist, at, played_ms }
    }

    /// The track as the queue knows it.
    pub fn track_ref(&self) -> &TrackRef {
        &self.track.0
    }
}

/// Played time after which a track of `duration_ms` counts as listened (`None`: unknown length).
pub fn listen_threshold_ms(duration_ms: Option<u64>) -> u64 {
    match duration_ms {
        Some(d) if d > 0 => (d / 2).clamp(MIN_LISTEN_MS.min(d), MAX_THRESHOLD_MS),
        _ => MIN_LISTEN_MS,
    }
}

/// Time span a statistics page covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Period {
    Week,
    #[default]
    Month,
    All,
}

impl Period {
    /// Start of the period, in seconds since the Unix epoch.
    fn since(
        self,
        now: u64,
    ) -> u64 {
        const DAY: u64 = 86_400;
        match self {
            Self::Week => now.saturating_sub(7 * DAY),
            Self::Month => now.saturating_sub(30 * DAY),
            Self::All => 0,
        }
    }
}

/// Totals over a period.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stats {
    pub listens: usize,
    pub total_ms: u64,
    /// Different tracks played.
    pub distinct_tracks: usize,
    /// Most listened artists first: name, listens, time in milliseconds.
    pub top_artists: Vec<(String, usize, u64)>,
    /// Most listened tracks first: title, artist, listens.
    pub top_tracks: Vec<(String, String, usize)>,
}

#[derive(Debug, Default)]
pub struct History {
    path: Option<PathBuf>,
    /// Oldest first.
    entries: Vec<Listen>,
}

impl History {
    pub fn load() -> Self {
        Self::load_from(mixtape_core::layout::history_file())
    }

    fn load_from(path: Option<PathBuf>) -> Self {
        let entries = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Vec<Listen>>(&b).ok())
            .unwrap_or_default();
        Self { path, entries }
    }

    /// Most recent first.
    pub fn recent(&self) -> impl Iterator<Item = &Listen> {
        self.entries.iter().rev()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Records a listen and saves the file.
    pub fn record(
        &mut self,
        listen: Listen,
    ) -> Result<(), String> {
        self.entries.push(listen);
        if self.entries.len() > MAX_ENTRIES {
            let excess = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(..excess);
        }
        self.save()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.entries.clear();
        self.save()
    }

    /// Adds listens made on another device, in the order of time, and saves the file.
    pub fn merge(
        &mut self,
        listens: Vec<Listen>,
    ) -> Result<(), String> {
        self.entries.extend(listens);
        // The same order everywhere, so that every device drops the same oldest ones.
        self.entries
            .sort_by(|a, b| (a.at, &a.title, &a.artist).cmp(&(b.at, &b.title, &b.artist)));
        self.entries
            .dedup_by(|a, b| (a.at, &a.title, &a.artist) == (b.at, &b.title, &b.artist));
        let excess = self.entries.len().saturating_sub(MAX_ENTRIES);
        self.entries.drain(..excess);
        self.save()
    }

    /// Erases the listens started up to `at` (seconds since the Unix epoch).
    pub fn forget_until(
        &mut self,
        at: u64,
    ) -> Result<(), String> {
        self.entries.retain(|l| l.at > at);
        self.save()
    }

    /// Totals and rankings over `period`, `now` being the current time in seconds.
    pub fn stats(
        &self,
        period: Period,
        now: u64,
        top: usize,
    ) -> Stats {
        let since = period.since(now);
        let mut stats = Stats::default();
        let mut artists: HashMap<&str, (usize, u64)> = HashMap::new();
        let mut tracks: HashMap<(&str, &str), usize> = HashMap::new();
        for l in self.entries.iter().filter(|l| l.at >= since) {
            stats.listens += 1;
            stats.total_ms += l.played_ms;
            let a = artists.entry(l.artist.as_str()).or_default();
            a.0 += 1;
            a.1 += l.played_ms;
            *tracks.entry((l.title.as_str(), l.artist.as_str())).or_default() += 1;
        }
        stats.distinct_tracks = tracks.len();
        let mut artists: Vec<_> = artists.into_iter().collect();
        // Ties: alphabetical, so the order does not shuffle between two draws.
        artists.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.cmp(&a.1.1)).then(a.0.cmp(b.0)));
        stats.top_artists = artists
            .into_iter()
            .take(top)
            .map(|(n, (c, ms))| (n.to_owned(), c, ms))
            .collect();
        let mut tracks: Vec<_> = tracks.into_iter().collect();
        tracks.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        stats.top_tracks = tracks
            .into_iter()
            .take(top)
            .map(|((t, a), c)| (t.to_owned(), a.to_owned(), c))
            .collect();
        stats
    }

    fn save(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec(&self.entries).map_err(|e| e.to_string())?;
        mixtape_core::atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::ProviderId;

    use super::*;

    fn listen(
        title: &str,
        artist: &str,
        at: u64,
        played_ms: u64,
    ) -> Listen {
        Listen {
            track: Track(TrackRef::new(ProviderId::YtMusic, title)),
            title: title.into(),
            artist: artist.into(),
            at,
            played_ms,
        }
    }

    #[test]
    fn a_listen_counts_after_half_the_track_within_limits() {
        assert_eq!(listen_threshold_ms(Some(200_000)), 100_000);
        assert_eq!(listen_threshold_ms(Some(600_000)), MAX_THRESHOLD_MS, "four minutes at most");
        assert_eq!(listen_threshold_ms(Some(40_000)), 30_000);
        assert_eq!(listen_threshold_ms(Some(20_000)), 20_000, "a very short track: all of it");
        assert_eq!(listen_threshold_ms(None), MIN_LISTEN_MS);
    }

    #[test]
    fn history_persists_most_recent_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("history.json"));
        let mut h = History::load_from(path.clone());
        h.record(listen("a", "X", 1, 100_000)).unwrap();
        h.record(listen("b", "Y", 2, 100_000)).unwrap();
        let again = History::load_from(path);
        let titles: Vec<_> = again.recent().map(|l| l.title.as_str()).collect();
        assert_eq!(titles, ["b", "a"]);
    }

    #[test]
    fn oldest_entries_are_dropped() {
        let mut h = History::default();
        for i in 0..MAX_ENTRIES as u64 + 5 {
            h.record(listen("t", "a", i, 1)).unwrap();
        }
        assert_eq!(h.len(), MAX_ENTRIES);
        assert_eq!(h.recent().last().unwrap().at, 5);
    }

    #[test]
    fn stats_rank_artists_and_respect_the_period() {
        let day = 86_400;
        let now = 100 * day;
        let mut h = History::default();
        h.record(listen("old", "Z", now - 60 * day, 60_000)).unwrap();
        h.record(listen("a", "X", now - 2 * day, 60_000)).unwrap();
        h.record(listen("a", "X", now - day, 60_000)).unwrap();
        h.record(listen("b", "Y", now - day, 90_000)).unwrap();

        let week = h.stats(Period::Week, now, 5);
        assert_eq!(week.listens, 3);
        assert_eq!(week.total_ms, 210_000);
        assert_eq!(week.distinct_tracks, 2);
        assert_eq!(week.top_artists[0], ("X".to_owned(), 2, 120_000));
        assert_eq!(week.top_tracks[0], ("a".to_owned(), "X".to_owned(), 2));

        assert_eq!(h.stats(Period::Month, now, 5).listens, 3, "60 days ago is out of the month");
        assert_eq!(h.stats(Period::All, now, 5).listens, 4);
        assert_eq!(h.stats(Period::All, now, 1).top_artists.len(), 1, "capped to `top`");
    }

    #[test]
    fn clearing_empties_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("history.json"));
        let mut h = History::load_from(path.clone());
        h.record(listen("a", "X", 1, 1)).unwrap();
        h.clear().unwrap();
        assert!(History::load_from(path).is_empty());
    }
}
