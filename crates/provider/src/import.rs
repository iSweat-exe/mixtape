//! Imports Spotify playlists into YouTube Music, without a Premium subscription.
//!
//! Sources:
//! - the **official export** of Spotify data (`Playlist1.json`,
//!   `YourLibrary.json`...): title, artist, album and URI of each track;
//! - the **link to a public playlist** (read by the spotify crate).
//!
//! Each track is searched on the target service, then sorted into three levels:
//! **automatic** (identical title and artist, compatible or unknown duration),
//! **to confirm** (close candidates, the user chooses), **not found**. The full state
//! is serializable: an interrupted import resumes where it stopped.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::matching::{self, Candidate};
use crate::{ProviderId, TrackMeta, TrackRef};

/// Track read from the source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceTrack {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u32>,
    /// Spotify ID, kept as the original reference.
    #[serde(default)]
    pub spotify_id: Option<String>,
}

impl SourceTrack {
    /// Reference to search for (metadata copied).
    pub fn want(&self) -> TrackRef {
        TrackRef {
            provider: ProviderId::Spotify,
            id: self.spotify_id.clone().unwrap_or_default(),
            isrc: None,
            title: Some(self.title.clone()),
            artist: Some(self.artist.clone()),
            duration_ms: self.duration_ms,
            artwork_url: None,
        }
    }

    /// Original Spotify reference (`spotify:ID`), if known.
    pub fn origin(&self) -> Option<String> {
        self.spotify_id.as_ref().map(|id| format!("spotify:{id}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcePlaylist {
    pub name: String,
    /// Liked tracks (`YourLibrary.json`) rather than a playlist.
    #[serde(default)]
    pub liked: bool,
    pub tracks: Vec<SourceTrack>,
}

/// Reads a file from the Spotify export. Files without tracks (listening history,
/// account data...) yield an empty list.
pub fn parse_export(json: &str) -> Result<Vec<SourcePlaylist>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let s = |x: &serde_json::Value, k: &str| x.get(k).and_then(|v| v.as_str()).map(str::to_owned);
    let id_of =
        |uri: Option<String>| uri.and_then(|u| u.strip_prefix("spotify:track:").map(str::to_owned));
    let mut out = Vec::new();
    // Playlist1.json : { "playlists": [ { "name", "items": [ { "track": {…} } ] } ] }
    if let Some(lists) = v.get("playlists").and_then(|p| p.as_array()) {
        for p in lists {
            let tracks = p
                .get("items")
                .and_then(|i| i.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|it| it.get("track").filter(|t| !t.is_null()))
                        .filter_map(|t| {
                            Some(SourceTrack {
                                title: s(t, "trackName")?,
                                artist: s(t, "artistName").unwrap_or_default(),
                                album: s(t, "albumName"),
                                duration_ms: None,
                                spotify_id: id_of(s(t, "trackUri")),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            out.push(SourcePlaylist {
                name: s(p, "name").unwrap_or_default(),
                liked: false,
                tracks,
            });
        }
    }
    // YourLibrary.json : { "tracks": [ { "artist", "album", "track", "uri" } ] }
    if let Some(tracks) = v.get("tracks").and_then(|t| t.as_array()) {
        let tracks: Vec<SourceTrack> = tracks
            .iter()
            .filter_map(|t| {
                Some(SourceTrack {
                    title: s(t, "track")?,
                    artist: s(t, "artist").unwrap_or_default(),
                    album: s(t, "album"),
                    duration_ms: None,
                    spotify_id: id_of(s(t, "uri")),
                })
            })
            .collect();
        if !tracks.is_empty() {
            out.push(SourcePlaylist { name: String::new(), liked: true, tracks });
        }
    }
    Ok(out)
}

/// Candidate kept on the target service (serializable).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub id: String,
    pub title: String,
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u32>,
    /// Cover art on the target service.
    #[serde(default)]
    pub artwork_url: Option<String>,
    /// Score from 0 to 1.
    pub score: f32,
}

impl Found {
    fn from(
        c: &Candidate,
        score: f32,
    ) -> Self {
        Self {
            id: c.track.id.clone(),
            title: c.meta.title.clone(),
            artists: c.meta.artists.clone(),
            album: c.meta.album.clone(),
            duration_ms: c.meta.duration_ms,
            artwork_url: c.meta.artwork_url.clone(),
            score,
        }
    }

    /// Reference on the target service, metadata copied.
    pub fn track(
        &self,
        provider: ProviderId,
    ) -> TrackRef {
        TrackRef {
            provider,
            id: self.id.clone(),
            isrc: None,
            title: Some(self.title.clone()),
            artist: Some(self.artists.join(", ")),
            duration_ms: self.duration_ms,
            artwork_url: self.artwork_url.clone(),
        }
    }

    pub fn meta(&self) -> TrackMeta {
        TrackMeta {
            title: self.title.clone(),
            artists: self.artists.clone(),
            album: self.album.clone(),
            duration_ms: self.duration_ms,
            isrc: None,
            artwork_url: None,
        }
    }

    /// Version kind, based on the title and album ("Live", "Clip"...).
    pub fn kind(&self) -> FoundKind {
        let t = matching::normalize(&self.title);
        if t.contains("live") {
            FoundKind::Live
        } else if t.contains("clip") || t.contains("video") || t.contains("official music") {
            FoundKind::Video
        } else if self.album.is_none() {
            FoundKind::Single
        } else {
            FoundKind::Album
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundKind {
    Album,
    Single,
    Live,
    Video,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Decision {
    Pending,
    /// Safe match, taken without asking.
    Auto {
        found: Found,
    },
    /// Close candidates: the user chooses (`choice` in `options`).
    Review {
        options: Vec<Found>,
        choice: usize,
    },
    /// Choice confirmed by the user.
    Confirmed {
        found: Found,
    },
    NotFound,
    /// Dismissed by the user.
    Skipped,
}

impl Decision {
    /// Chosen track, if any.
    pub fn chosen(&self) -> Option<&Found> {
        match self {
            Decision::Auto { found } | Decision::Confirmed { found } => Some(found),
            _ => None,
        }
    }
}

/// Score below which a candidate is not proposed.
const MIN_REVIEW: f32 = 0.45;
/// Candidates offered in review.
const MAX_OPTIONS: usize = 3;

/// Sorts the candidates of an imported track.
///
/// The Spotify export has no durations: without a known duration, an identical title
/// and artist are enough for an automatic match (score 0.9).
pub fn decide(
    want: &SourceTrack,
    candidates: &[Candidate],
) -> Decision {
    let w = want.want();
    let mut scored: Vec<(&Candidate, f32, bool)> = candidates
        .iter()
        .map(|c| {
            let (s, certain) = matching::score(&w, &c.meta);
            let auto = certain || (w.duration_ms.is_none() && s >= 0.9 - f32::EPSILON);
            (c, s, auto)
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let Some((c, s, _)) = scored.iter().find(|(_, _, auto)| *auto) {
        return Decision::Auto { found: Found::from(c, *s) };
    }
    let options: Vec<Found> = scored
        .iter()
        .filter(|(_, s, _)| *s >= MIN_REVIEW)
        .take(MAX_OPTIONS)
        .map(|(c, s, _)| Found::from(c, *s))
        .collect();
    if options.is_empty() { Decision::NotFound } else { Decision::Review { options, choice: 0 } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobItem {
    pub source: SourceTrack,
    pub decision: Decision,
    /// Consecutive network failures (growing delay).
    #[serde(default)]
    pub attempts: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobPlaylist {
    pub name: String,
    #[serde(default)]
    pub liked: bool,
    /// Included in the import (checkbox ticked on the Files step).
    #[serde(default = "yes")]
    pub selected: bool,
    pub items: Vec<JobItem>,
}

fn yes() -> bool {
    true
}

/// Import step, in screen order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    #[default]
    Files,
    Matching,
    Review,
    Done,
}

/// Full import, saved to disk after each processed track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ImportJob {
    pub step: Step,
    pub playlists: Vec<JobPlaylist>,
    /// Also create the playlists in the YouTube Music library.
    #[serde(default)]
    pub to_youtube: bool,
}

/// Counters for the progress bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub total: usize,
    pub done: usize,
    pub auto: usize,
    pub review: usize,
    pub not_found: usize,
}

impl ImportJob {
    pub fn add(
        &mut self,
        lists: Vec<SourcePlaylist>,
    ) {
        for l in lists {
            if l.tracks.is_empty() {
                continue;
            }
            // The same file dropped twice does not duplicate the playlist.
            if self
                .playlists
                .iter()
                .any(|p| p.name == l.name && p.liked == l.liked && p.items.len() == l.tracks.len())
            {
                continue;
            }
            self.playlists.push(JobPlaylist {
                name: l.name,
                liked: l.liked,
                selected: true,
                items: l
                    .tracks
                    .into_iter()
                    .map(|source| JobItem { source, decision: Decision::Pending, attempts: 0 })
                    .collect(),
            });
        }
    }

    fn selected(&self) -> impl Iterator<Item = &JobItem> {
        self.playlists.iter().filter(|p| p.selected).flat_map(|p| p.items.iter())
    }

    pub fn counts(&self) -> Counts {
        let mut c = Counts::default();
        for it in self.selected() {
            c.total += 1;
            match it.decision {
                Decision::Pending => {}
                Decision::Auto { .. } | Decision::Confirmed { .. } => {
                    c.done += 1;
                    c.auto += 1;
                }
                Decision::Review { .. } => {
                    c.done += 1;
                    c.review += 1;
                }
                Decision::NotFound | Decision::Skipped => {
                    c.done += 1;
                    c.not_found += 1;
                }
            }
        }
        c
    }

    /// Next track to search: (playlist, track).
    pub fn next_pending(&self) -> Option<(usize, usize)> {
        self.playlists
            .iter()
            .enumerate()
            .filter(|(_, p)| p.selected)
            .find_map(|(pi, p)| {
                p.items
                    .iter()
                    .position(|it| it.decision == Decision::Pending)
                    .map(|ii| (pi, ii))
            })
    }

    /// Tracks to confirm, in order: (playlist, track).
    pub fn reviews(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (pi, p) in self.playlists.iter().enumerate().filter(|(_, p)| p.selected) {
            for (ii, it) in p.items.iter().enumerate() {
                if matches!(it.decision, Decision::Review { .. }) {
                    out.push((pi, ii));
                }
            }
        }
        out
    }

    pub fn not_found(&self) -> Vec<&SourceTrack> {
        self.selected()
            .filter(|it| it.decision == Decision::NotFound)
            .map(|it| &it.source)
            .collect()
    }

    pub fn item_mut(
        &mut self,
        at: (usize, usize),
    ) -> Option<&mut JobItem> {
        self.playlists.get_mut(at.0)?.items.get_mut(at.1)
    }

    pub fn item(
        &self,
        at: (usize, usize),
    ) -> Option<&JobItem> {
        self.playlists.get(at.0)?.items.get(at.1)
    }

    /// Result of a track search (`Err`: network failure, will retry).
    pub fn record(
        &mut self,
        at: (usize, usize),
        result: Result<Decision, ()>,
    ) {
        if let Some(it) = self.item_mut(at) {
            match result {
                Ok(d) => {
                    it.decision = d;
                    it.attempts = 0;
                }
                Err(()) => {
                    it.attempts += 1;
                    // After several failures, the track is "not found" for now
                    // (it keeps its original reference).
                    if it.attempts >= MAX_ATTEMPTS {
                        it.decision = Decision::NotFound;
                    }
                }
            }
        }
    }

    /// Choice of a candidate in a review.
    pub fn choose(
        &mut self,
        at: (usize, usize),
        choice: usize,
    ) {
        if let Some(it) = self.item_mut(at)
            && let Decision::Review { options, .. } = &it.decision
            && choice < options.len()
        {
            let options = options.clone();
            it.decision = Decision::Review { options, choice };
        }
    }

    pub fn confirm(
        &mut self,
        at: (usize, usize),
    ) {
        if let Some(it) = self.item_mut(at)
            && let Decision::Review { options, choice } = &it.decision
        {
            let found = options[*choice].clone();
            it.decision = Decision::Confirmed { found };
        }
    }

    pub fn skip(
        &mut self,
        at: (usize, usize),
    ) {
        if let Some(it) = self.item_mut(at) {
            it.decision = Decision::Skipped;
        }
    }

    /// Tracks of a playlist to save: the chosen track (with its original reference),
    /// or the Spotify reference itself when nothing was found (the fallback will search
    /// for it again at playback).
    pub fn result_tracks(
        &self,
        pi: usize,
        target: ProviderId,
    ) -> Vec<(TrackRef, Option<String>)> {
        let Some(p) = self.playlists.get(pi) else {
            return Vec::new();
        };
        p.items
            .iter()
            .filter_map(|it| match &it.decision {
                Decision::Skipped => None,
                d => match d.chosen() {
                    Some(f) => Some((f.track(target), it.source.origin())),
                    None => it.source.spotify_id.as_ref().map(|_| (it.source.want(), None)),
                },
            })
            .collect()
    }
}

/// Network failures before giving up on a track.
pub const MAX_ATTEMPTS: u32 = 6;

/// Delay between two requests: spaced to avoid being blocked, then growing
/// after each failure (1 s, 2 s, 4 s... up to 60 s).
pub fn delay(attempts: u32) -> Duration {
    if attempts == 0 {
        Duration::from_millis(400)
    } else {
        Duration::from_secs((1u64 << (attempts - 1).min(6)).min(60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(
        id: &str,
        title: &str,
        artist: &str,
        secs: Option<u32>,
    ) -> Candidate {
        Candidate {
            track: TrackRef::new(ProviderId::YtMusic, id),
            meta: TrackMeta {
                title: title.into(),
                artists: vec![artist.into()],
                album: Some("Album".into()),
                duration_ms: secs.map(|s| s * 1000),
                isrc: None,
                artwork_url: None,
            },
        }
    }

    fn source(
        title: &str,
        artist: &str,
    ) -> SourceTrack {
        SourceTrack {
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms: None,
            spotify_id: Some("sp1".into()),
        }
    }

    #[test]
    fn reads_playlists_and_library_from_the_export() {
        let playlists = r#"{"playlists":[{"name":"Road","lastModifiedDate":"2026-01-01","items":[
            {"track":{"trackName":"Septembre","artistName":"Clair","albumName":"S","trackUri":"spotify:track:abc"},"episode":null},
            {"track":null,"episode":{"episodeName":"Podcast"}}]}]}"#;
        let p = parse_export(playlists).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].name, "Road");
        assert_eq!(p[0].tracks.len(), 1, "episodes are ignored");
        assert_eq!(p[0].tracks[0].spotify_id.as_deref(), Some("abc"));

        let library = r#"{"tracks":[{"artist":"Pomme","album":"A","track":"Les sentiments","uri":"spotify:track:x"}],"albums":[]}"#;
        let l = parse_export(library).unwrap();
        assert!(l[0].liked);
        assert_eq!(l[0].tracks[0].title, "Les sentiments");
        assert!(parse_export(r#"{"streams":[]}"#).unwrap().is_empty());
    }

    #[test]
    fn three_levels() {
        let s = source("Les sentiments", "Pomme");
        // Identical title and artist, unknown duration: automatic.
        assert!(matches!(
            decide(&s, &[cand("a", "Les sentiments", "Pomme", Some(198))]),
            Decision::Auto { .. }
        ));
        // Close only: to confirm.
        assert!(matches!(
            decide(&s, &[cand("b", "Les sentiments (Live)", "Pomme", Some(260))]),
            Decision::Review { .. }
        ));
        // Nothing close: not found.
        assert_eq!(decide(&s, &[cand("c", "Something else", "Someone", None)]), Decision::NotFound);
    }

    #[test]
    fn job_resumes_and_keeps_origins() {
        let mut job = ImportJob::default();
        job.add(vec![SourcePlaylist {
            name: "Road".into(),
            liked: false,
            tracks: vec![source("A", "X"), source("B", "Y")],
        }]);
        assert_eq!(job.next_pending(), Some((0, 0)));
        job.record((0, 0), Ok(decide(&source("A", "X"), &[cand("ya", "A", "X", None)])));
        // Network failure: the track stays to search, with a growing delay.
        job.record((0, 1), Err(()));
        assert_eq!(job.next_pending(), Some((0, 1)));
        assert!(delay(job.item((0, 1)).unwrap().attempts) >= Duration::from_secs(1));
        // Serialized then reloaded: resume at the same place.
        let saved = serde_json::to_string(&job).unwrap();
        let mut job: ImportJob = serde_json::from_str(&saved).unwrap();
        assert_eq!(job.next_pending(), Some((0, 1)));
        job.record((0, 1), Ok(Decision::NotFound));
        let c = job.counts();
        assert_eq!((c.total, c.done, c.auto, c.not_found), (2, 2, 1, 1));
        let tracks = job.result_tracks(0, ProviderId::YtMusic);
        assert_eq!(tracks[0].0.provider, ProviderId::YtMusic);
        assert_eq!(tracks[0].1.as_deref(), Some("spotify:sp1"));
        // Not found: the Spotify reference stays in the playlist.
        assert_eq!(tracks[1].0.provider, ProviderId::Spotify);
    }
}
