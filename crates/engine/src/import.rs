//! Spotify import: playlists from the export files or a public link, matched one by one on
//! YouTube Music, reviewed, then kept as Mixtape playlists. The job is saved after each track,
//! so an import interrupted by closing the application goes on at the next launch.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::import::{
    Decision, Found, ImportJob, SourcePlaylist, SourceTrack, Step, decide, delay, parse_export,
};
use mixtape_provider::matching::{self, Candidate, query_for};
use mixtape_provider::{Item, Kind, Provider};
use serde::Serialize;

use crate::{Playlists, Services, TrackDto};

/// Origin recorded on the playlists an import creates.
const ORIGIN: &str = "spotify-import";

/// The tracks of a playlist to create, with their Spotify origin.
type Tracks = Vec<(TrackRef, Option<String>)>;

/// The search tracks are matched with.
pub trait ImportSearch {
    /// `Err` when the service could not be reached: the track is tried again later.
    fn candidates(
        &self,
        query: &str,
    ) -> Result<Vec<Candidate>, String>;
}

impl ImportSearch for Services {
    fn candidates(
        &self,
        query: &str,
    ) -> Result<Vec<Candidate>, String> {
        let items = futures::executor::block_on(self.ytmusic.search(query, Kind::Track))
            .map_err(|e| e.to_string())?;
        Ok(items
            .into_iter()
            .filter_map(|item| match item {
                Item::Track { track, meta } => Some(Candidate { track, meta }),
                _ => None,
            })
            .collect())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportPlaylistDto {
    pub name: String,
    pub liked: bool,
    pub selected: bool,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissingDto {
    pub title: String,
    pub artist: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CandidateDto {
    pub track: TrackDto,
    /// From 0 to 100.
    pub score: u8,
}

/// A track whose match the person has to choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewDto {
    pub playlist: usize,
    pub item: usize,
    pub title: String,
    pub artist: String,
    pub options: Vec<CandidateDto>,
    pub choice: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreatedDto {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDto {
    /// `files`, `matching`, `review` or `done`.
    pub step: &'static str,
    pub playlists: Vec<ImportPlaylistDto>,
    pub total: usize,
    pub done: usize,
    pub matched: usize,
    pub to_review: usize,
    pub not_found: usize,
    pub review: Option<ReviewDto>,
    pub missing: Vec<MissingDto>,
    pub created: Vec<CreatedDto>,
}

/// Names given to the playlists that have none, translated by the interface.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ImportNames {
    pub liked: String,
    pub untitled: String,
}

#[derive(Default)]
struct State {
    job: ImportJob,
    created: Vec<CreatedDto>,
    /// A matching thread is running.
    working: bool,
}

pub struct Importer {
    state: Mutex<State>,
    path: Option<PathBuf>,
}

impl std::fmt::Debug for Importer {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("Importer")
    }
}

fn found_dto(found: &Found) -> CandidateDto {
    CandidateDto {
        track: TrackDto::from(&found.track(ProviderId::YtMusic)),
        score: (found.score * 100.0).round().clamp(0.0, 100.0) as u8,
    }
}

/// The first three candidates, however far off: the person is the one searching.
fn offered(
    source: &SourceTrack,
    candidates: &[Candidate],
) -> Vec<Found> {
    candidates
        .iter()
        .take(3)
        .map(|c| {
            let (score, _) = matching::score(&source.want(), &c.meta);
            Found {
                id: c.track.id.clone(),
                title: c.meta.title.clone(),
                artists: c.meta.artists.clone(),
                album: c.meta.album.clone(),
                duration_ms: c.meta.duration_ms,
                artwork_url: c.meta.artwork_url.clone(),
                score,
            }
        })
        .collect()
}

impl Importer {
    /// Reads the saved job of the active profile.
    pub fn load() -> Self {
        Self::at(mixtape_core::layout::import_file())
    }

    fn at(path: Option<PathBuf>) -> Self {
        let job = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { state: Mutex::new(State { job, ..State::default() }), path }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(
        &self,
        job: &ImportJob,
    ) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Losing the file only means matching again.
        if let Ok(bytes) = serde_json::to_vec(job) {
            let _ = mixtape_core::atomic_write(path, &bytes);
        }
    }

    fn change<T>(
        &self,
        change: impl FnOnce(&mut State) -> T,
    ) -> T {
        let mut state = self.state();
        let out = change(&mut state);
        self.save(&state.job);
        out
    }

    pub fn view(&self) -> ImportDto {
        let state = self.state();
        let job = &state.job;
        let counts = job.counts();
        let review = job.reviews().first().and_then(|&(playlist, item)| {
            let found = job.playlists.get(playlist)?.items.get(item)?;
            let Decision::Review { options, choice } = &found.decision else {
                return None;
            };
            Some(ReviewDto {
                playlist,
                item,
                title: found.source.title.clone(),
                artist: found.source.artist.clone(),
                options: options.iter().map(found_dto).collect(),
                choice: *choice,
            })
        });
        ImportDto {
            step: match job.step {
                Step::Files => "files",
                Step::Matching => "matching",
                Step::Review => "review",
                Step::Done => "done",
            },
            playlists: job
                .playlists
                .iter()
                .map(|p| ImportPlaylistDto {
                    name: p.name.clone(),
                    liked: p.liked,
                    selected: p.selected,
                    count: p.items.len(),
                })
                .collect(),
            total: counts.total,
            done: counts.done,
            matched: counts.auto,
            to_review: job.reviews().len(),
            not_found: counts.not_found,
            review,
            missing: job
                .not_found()
                .into_iter()
                .map(|t| MissingDto { title: t.title.clone(), artist: t.artist.clone() })
                .collect(),
            created: state.created.clone(),
        }
    }

    fn add(
        &self,
        lists: Vec<SourcePlaylist>,
    ) -> Result<(), String> {
        if lists.iter().all(|l| l.tracks.is_empty()) {
            return Err("no track to import".into());
        }
        self.change(|state| {
            // A finished import makes way for the next one.
            if state.job.step == Step::Done {
                state.job = ImportJob::default();
                state.created.clear();
            }
            state.job.add(lists);
            state.job.step = Step::Files;
        });
        Ok(())
    }

    /// The content of one of the JSON files of a Spotify data export.
    pub fn add_export(
        &self,
        json: &str,
    ) -> Result<(), String> {
        self.add(parse_export(json)?)
    }

    /// A public playlist from its link. Blocking.
    pub fn add_link(
        &self,
        link: &str,
    ) -> Result<(), String> {
        let id = mixtape_provider_spotify::public::playlist_id(link)
            .ok_or("not the link of a Spotify playlist")?;
        let (name, tracks) =
            mixtape_provider_spotify::public::playlist(&id).map_err(|e| e.to_string())?;
        let tracks = tracks
            .into_iter()
            .map(|t| SourceTrack {
                title: t.meta.title,
                artist: t.meta.artists.join(", "),
                album: t.meta.album,
                duration_ms: t.meta.duration_ms,
                spotify_id: t.id,
            })
            .collect();
        self.add(vec![SourcePlaylist { name, liked: false, tracks }])
    }

    pub fn select(
        &self,
        playlist: usize,
        selected: bool,
    ) {
        self.change(|state| {
            if let Some(p) = state.job.playlists.get_mut(playlist) {
                p.selected = selected;
            }
        });
    }

    pub fn start(&self) {
        self.change(|state| {
            if state.job.next_pending().is_some() {
                state.job.step = Step::Matching;
            }
        });
    }

    /// Takes the right to run the matching loop: one at a time.
    pub fn claim(&self) -> bool {
        let mut state = self.state();
        let free = !state.working && state.job.step == Step::Matching;
        state.working |= free;
        free
    }

    /// Matches the next track, and says how long to wait before the following one. `None`
    /// when there is nothing left to match; the right taken by [`claim`](Self::claim) is
    /// then given back.
    pub fn step(
        &self,
        search: &impl ImportSearch,
    ) -> Option<Duration> {
        let next = {
            let mut state = self.state();
            let job = &mut state.job;
            let next = (job.step == Step::Matching)
                .then(|| job.next_pending())
                .flatten()
                .and_then(|at| Some((at, job.item(at)?.clone())));
            if next.is_none() {
                if job.step == Step::Matching {
                    job.step = Step::Review;
                    self.save(job);
                }
                state.working = false;
            }
            next
        };
        let (at, item) = next?;
        // The search happens without the lock: the screen stays readable.
        let result = match query_for(&item.source.want()) {
            Some(query) => search
                .candidates(&query)
                .map(|found| decide(&item.source, &found))
                .map_err(|_| ()),
            None => Ok(Decision::NotFound),
        };
        self.change(|state| {
            // Cancelled meanwhile: the answer is for a job that is gone.
            if state.job.item(at).is_some_and(|now| now.source == item.source) {
                state.job.record(at, result);
            }
        });
        Some(delay(item.attempts))
    }

    pub fn choose(
        &self,
        playlist: usize,
        item: usize,
        option: usize,
    ) {
        self.change(|state| state.job.choose((playlist, item), option));
    }

    pub fn confirm(
        &self,
        playlist: usize,
        item: usize,
    ) {
        self.change(|state| state.job.confirm((playlist, item)));
    }

    pub fn skip(
        &self,
        playlist: usize,
        item: usize,
    ) {
        self.change(|state| state.job.skip((playlist, item)));
    }

    /// Looks a track up with the person's own words. Blocking.
    pub fn search_again(
        &self,
        playlist: usize,
        item: usize,
        query: &str,
        search: &impl ImportSearch,
    ) -> Result<(), String> {
        let at = (playlist, item);
        let source = self.state().job.item(at).map(|i| i.source.clone()).ok_or("unknown track")?;
        let found = search.candidates(query.trim())?;
        let options = offered(&source, &found);
        if options.is_empty() {
            return Err("nothing found".into());
        }
        self.change(|state| {
            if let Some(it) = state.job.item_mut(at) {
                it.decision = Decision::Review { options, choice: 0 };
            }
        });
        Ok(())
    }

    /// Forgets the job.
    pub fn reset(&self) {
        self.change(|state| {
            state.job = ImportJob::default();
            state.created.clear();
        });
    }

    /// Creates the playlists; reviews left open take their first candidate. With `youtube`,
    /// they are also copied into the YouTube Music library. Blocking.
    pub fn finish(
        &self,
        names: &ImportNames,
        playlists: &Playlists,
        youtube: Option<&Services>,
    ) -> Result<(), String> {
        let lists: Vec<(String, Tracks)> = self.change(|state| {
            for at in state.job.reviews() {
                state.job.confirm(at);
            }
            state
                .job
                .playlists
                .iter()
                .enumerate()
                .filter(|(_, p)| p.selected)
                .map(|(i, p)| {
                    let name = if p.liked {
                        names.liked.clone()
                    } else if p.name.trim().is_empty() {
                        names.untitled.clone()
                    } else {
                        p.name.clone()
                    };
                    (name, state.job.result_tracks(i, ProviderId::YtMusic))
                })
                .collect()
        });
        let mut created = Vec::new();
        for (name, tracks) in &lists {
            let id = playlists.create_imported(name, ORIGIN, tracks)?;
            created.push(CreatedDto { id, title: name.clone() });
        }
        self.change(|state| {
            state.job.step = Step::Done;
            state.created = created;
        });
        // After the playlists: a refusal from YouTube must not lose the import.
        if let Some(services) = youtube.filter(|s| s.signed_in()) {
            for (name, tracks) in &lists {
                let ids: Vec<String> = tracks
                    .iter()
                    .filter(|(t, _)| t.provider == ProviderId::YtMusic)
                    .map(|(t, _)| t.id.clone())
                    .collect();
                if !ids.is_empty() {
                    services.ytmusic.create_playlist(name, &ids).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use mixtape_provider::TrackMeta;

    use super::*;

    struct Finds;

    impl ImportSearch for Finds {
        fn candidates(
            &self,
            query: &str,
        ) -> Result<Vec<Candidate>, String> {
            if query.contains("Unknown") {
                return Ok(Vec::new());
            }
            Ok(vec![Candidate {
                track: TrackRef::new(ProviderId::YtMusic, "video"),
                meta: TrackMeta {
                    title: "Song".into(),
                    artists: vec!["Band".into()],
                    album: None,
                    duration_ms: None,
                    isrc: None,
                    artwork_url: None,
                },
            }])
        }
    }

    const EXPORT: &str = r#"{"playlists":[{"name":"Road","items":[
        {"track":{"trackName":"Song","artistName":"Band"}},
        {"track":{"trackName":"Unknown","artistName":"Nobody"}}]}]}"#;

    #[test]
    fn a_job_is_matched_saved_and_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("import.json");
        let importer = Importer::at(Some(path.clone()));
        importer.add_export(EXPORT).unwrap();
        assert_eq!((importer.view().step, importer.view().total), ("files", 2));
        importer.start();
        assert!(importer.claim());
        assert!(!importer.claim(), "one matching loop at a time");
        while importer.step(&Finds).is_some() {}
        let view = importer.view();
        assert_eq!((view.step, view.matched, view.not_found), ("review", 1, 1));
        assert_eq!(view.missing[0].title, "Unknown");

        let again = Importer::at(Some(path)).view();
        assert_eq!((again.step, again.matched), ("review", 1));
    }

    #[test]
    fn a_file_without_tracks_is_refused() {
        let importer = Importer::at(None);
        assert!(importer.add_export("{}").is_err());
        assert!(importer.add_export("not json").is_err());
        assert!(importer.add_link("https://example.com").is_err());
    }
}
