//! What plays after the queue: there is always something. Tracks close to the last one first,
//! then the recommendations of the home page (the account's own when signed in), then tracks
//! close to what the user likes, and those themselves when the network gives nothing.

use mixtape_core::TrackRef;
use mixtape_provider_ytmusic::HomeItem;

use crate::Services;
use crate::services::song_ref;

/// Below this many tracks, the next source is asked too.
const ENOUGH: usize = 5;

/// What is known of the user when looking for the next tracks.
#[derive(Debug, Clone, Default)]
pub struct Tastes {
    /// A few tracks they like or often come back to.
    pub favorites: Vec<TrackRef>,
    /// Heard or proposed lately: only proposed again when there is nothing else.
    pub lately: Vec<TrackRef>,
}

/// The same song may come from two services.
fn same_song(
    a: &TrackRef,
    b: &TrackRef,
) -> bool {
    let name =
        |t: &TrackRef| Some((t.title.as_ref()?.to_lowercase(), t.artist.as_ref()?.to_lowercase()));
    a.same_track(b) || name(a).is_some_and(|a| Some(a) == name(b))
}

/// Up to `limit` tracks of the sources, in order, none of them being in `queue`. A source is
/// only asked for when the previous ones did not give enough.
fn choose(
    sources: impl Iterator<Item = Vec<TrackRef>>,
    queue: &[TrackRef],
    lately: &[TrackRef],
    limit: usize,
) -> Vec<TrackRef> {
    let mut found: Vec<TrackRef> = Vec::new();
    let mut already: Vec<TrackRef> = Vec::new();
    for source in sources {
        for track in source {
            let among = |list: &[TrackRef]| list.iter().any(|t| same_song(t, &track));
            if among(queue) || among(&found) || among(&already) {
                continue;
            }
            if among(lately) { already.push(track) } else { found.push(track) }
        }
        if found.len() >= ENOUGH.min(limit) {
            break;
        }
    }
    // Better heard twice than silence.
    if found.is_empty() {
        found = already;
    }
    found.truncate(limit);
    found
}

impl Services {
    /// Tracks to follow `seed`, the last of `queue`. Blocking.
    pub fn next_up(
        &self,
        seed: &TrackRef,
        queue: &[TrackRef],
        tastes: &Tastes,
        limit: usize,
    ) -> Vec<TrackRef> {
        let similar = |seed: &TrackRef| self.similar(seed).unwrap_or_default();
        let home = || {
            let shelves = self.ytmusic.home().map(|page| page.shelves).unwrap_or_default();
            let songs = shelves.iter().flat_map(|s| &s.items).filter_map(|item| match item {
                HomeItem::Song(song) => Some(song_ref(song)),
                _ => None,
            });
            songs.collect()
        };
        let sources = std::iter::once_with(|| similar(seed))
            .chain(std::iter::once_with(home))
            .chain(tastes.favorites.iter().take(2).map(similar))
            .chain(std::iter::once_with(|| tastes.favorites.clone()));
        choose(sources, queue, &tastes.lately, limit)
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::ProviderId;

    use super::*;

    fn tracks(ids: &str) -> Vec<TrackRef> {
        ids.split_whitespace()
            .map(|id| TrackRef::new(ProviderId::YtMusic, id))
            .collect()
    }

    fn ids(tracks: &[TrackRef]) -> String {
        tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_first_source_is_enough_when_it_gives_enough() {
        let sources = ["a b c d e f g", "x"].into_iter().map(|s| {
            assert_ne!(s, "x", "asked for nothing");
            tracks(s)
        });
        assert_eq!(ids(&choose(sources, &tracks("a"), &tracks("c"), 5)), "b d e f g");
    }

    #[test]
    fn the_other_sources_complete_it() {
        let sources = ["", "a b", "b c"].into_iter().map(tracks);
        assert_eq!(ids(&choose(sources, &tracks("a"), &[], 10)), "b c");
    }

    #[test]
    fn what_was_heard_lately_is_better_than_nothing() {
        let sources = || ["a b", "c"].into_iter().map(tracks);
        assert_eq!(ids(&choose(sources(), &tracks("a"), &tracks("b"), 10)), "c");
        assert_eq!(ids(&choose(sources(), &tracks("a"), &tracks("b c"), 10)), "b c");
    }

    #[test]
    fn a_song_of_the_queue_is_known_on_another_service() {
        let named = |provider, id: &str| TrackRef {
            title: Some("One".into()),
            artist: Some(if id == "1" { "Metallica" } else { "METALLICA" }.into()),
            ..TrackRef::new(provider, id)
        };
        let queue = [named(ProviderId::Spotify, "1")];
        let sources = std::iter::once(vec![named(ProviderId::YtMusic, "2")]);
        assert!(choose(sources, &queue, &[], 10).is_empty());
    }

    /// Against the real service: `cargo test -p mixtape-engine -- --ignored --nocapture real`.
    #[test]
    #[ignore]
    fn real_recommendations_follow_a_track() {
        let services = Services::default();
        let seed = TrackRef {
            title: Some("Get Lucky".into()),
            artist: Some("Daft Punk".into()),
            ..TrackRef::new(ProviderId::Spotify, "x")
        };
        let mut queue = vec![seed.clone()];
        for turn in 0..3 {
            let last = queue.last().unwrap().clone();
            let found = services.next_up(&last, &queue, &Tastes::default(), 10);
            for t in &found {
                println!("{turn}: {:?} - {:?}", t.artist, t.title);
            }
            assert!(!found.is_empty());
            queue.extend(found);
        }
    }
}
