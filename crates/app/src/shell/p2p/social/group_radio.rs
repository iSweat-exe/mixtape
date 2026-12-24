//! Group radio: during a shared session, the host's queue is refilled from the tastes of
//! everyone listening.
//!
//! Each participant is represented by tracks we already know about them: those they
//! proposed or added. The YouTube Music radio of a few of these is mixed, tracks several
//! radios agree on first. Nothing new is asked of the other devices.

use std::collections::HashSet;

use mixtape_p2p::{ListenView, PublicKey};

use super::*;
use crate::shell::player::radio::similar;
use crate::shell::screens::search::RemoteTrack;

/// The queue is refilled when fewer tracks than this are left.
const LOW_QUEUE: usize = 3;
/// Tracks added each time.
const ADDED: usize = 6;
/// Radios asked for each time, and tracks each participant may bring.
const MAX_SEEDS: usize = 5;
const SEEDS_EACH: usize = 2;
/// Tracks remembered per participant.
const REMEMBERED: usize = 10;
/// Wait after an attempt that brought nothing.
const RETRY_MS: u64 = 30_000;

/// State of the group radio, on the host.
#[derive(Debug, Default)]
pub struct GroupRadio {
    pub on: bool,
    busy: bool,
    retry_after_ms: u64,
    /// Tracks each guest proposed during the session, newest first.
    proposed: HashMap<PublicKey, Vec<TrackRef>>,
}

impl GroupRadio {
    pub fn remember(
        &mut self,
        from: PublicKey,
        track: TrackRef,
    ) {
        let list = self.proposed.entry(from).or_default();
        list.retain(|t| !t.same_track(&track));
        list.insert(0, track);
        list.truncate(REMEMBERED);
    }
}

/// The tracks to start from: in turn one per participant, so nobody takes all the places.
fn pick_seeds(people: &[Vec<TrackRef>]) -> Vec<TrackRef> {
    let mut seeds: Vec<TrackRef> = Vec::new();
    for round in 0..SEEDS_EACH {
        for tracks in people {
            if seeds.len() == MAX_SEEDS {
                return seeds;
            }
            // The first of theirs not already taken for someone else.
            if let Some(t) =
                tracks.iter().skip(round).find(|t| !seeds.iter().any(|s| s.same_track(t)))
            {
                seeds.push(t.clone());
            }
        }
    }
    seeds
}

/// Mixes the radios: tracks found in several come first, then each radio in turn. Tracks
/// whose identifier is in `known` are left out.
fn blend(
    radios: &[Vec<RemoteTrack>],
    known: &HashSet<String>,
    count: usize,
) -> Vec<RemoteTrack> {
    // (track, number of radios holding it), in order of first appearance, turn by turn.
    let mut found: Vec<(&RemoteTrack, usize)> = Vec::new();
    let longest = radios.iter().map(Vec::len).max().unwrap_or(0);
    let mut counted: HashSet<(usize, &str)> = HashSet::new();
    for rank in 0..longest {
        for (radio, tracks) in radios.iter().enumerate() {
            let Some(track) = tracks.get(rank) else {
                continue;
            };
            if known.contains(&track.id) || !counted.insert((radio, track.id.as_str())) {
                continue;
            }
            match found.iter_mut().find(|(t, _)| t.id == track.id) {
                Some((_, n)) => *n += 1,
                None => found.push((track, 1)),
            }
        }
    }
    // Stable: tracks with the same count keep their turn-by-turn order.
    found.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    found.into_iter().take(count).map(|(t, _)| t.clone()).collect()
}

impl AppShell {
    /// What is known of each participant's taste, newest first.
    fn tastes(
        &self,
        view: &ListenView,
    ) -> Vec<Vec<TrackRef>> {
        view.participants
            .iter()
            .map(|p| {
                if p.is_me {
                    // The host's own: what is playing and what was queued before it.
                    let end = self.queue.current_index().map_or(0, |i| i + 1);
                    return self.queue.tracks().iter().take(end).rev().cloned().collect();
                }
                let mut tracks =
                    self.social.group_radio.proposed.get(&p.user).cloned().unwrap_or_default();
                if let Some(f) = self.social.friends.iter().find(|f| f.user == p.user) {
                    tracks.extend(f.added.iter().map(|a| a.track.clone()));
                }
                tracks
            })
            .filter(|tracks: &Vec<TrackRef>| !tracks.is_empty())
            .collect()
    }

    /// Host, called while publishing: refills a queue that is running low.
    pub(super) fn group_radio_tick(
        &mut self,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) {
        let radio = &self.social.group_radio;
        if !radio.on || radio.busy || now_ms() < radio.retry_after_ms {
            return;
        }
        if self.queue.current().is_none() || self.queue.upcoming().count() >= LOW_QUEUE {
            return;
        }
        let people = self.tastes(view);
        let seeds: Vec<(TrackRef, String)> = pick_seeds(&people)
            .into_iter()
            .filter_map(|t| {
                let d = self.display(&t)?;
                let query = format!("{} {}", d.artist, d.title);
                Some((t, query))
            })
            .collect();
        if seeds.is_empty() {
            return;
        }
        let listeners = people.len();
        let session = view.id;
        self.social.group_radio.busy = true;
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move {
            seeds
                .iter()
                .filter_map(|(seed, query)| similar(&yt, seed, query).ok())
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let radios = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.social.group_radio.busy = false;
                // Turned off, session over or handed over while we were asking.
                let still_host =
                    shell.social.listen.as_ref().is_some_and(|v| v.id == session && v.am_host);
                if !still_host || !shell.social.group_radio.on {
                    return;
                }
                let radios: Vec<Vec<RemoteTrack>> = radios
                    .iter()
                    .map(|songs| songs.iter().map(RemoteTrack::from_song).collect())
                    .collect();
                let known = shell.queue.tracks().iter().map(|t| t.id.clone()).collect();
                let fresh = blend(&radios, &known, ADDED);
                if fresh.is_empty() {
                    shell.social.group_radio.retry_after_ms = now_ms() + RETRY_MS;
                    shell.social.message = Some((false, t!("listen-group-radio-empty")));
                } else {
                    let count = fresh.len();
                    for track in fresh {
                        let reference = track.track_ref();
                        if let Some(url) = track.artwork_url.clone() {
                            shell.ensure_artwork(&url, cx);
                        }
                        shell.services.catalog.insert(track.id.clone(), track);
                        shell.queue.add_to_queue(reference);
                    }
                    shell.social.message = Some((
                        true,
                        t!("listen-group-radio-added", count = count, people = listeners),
                    ));
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's `test` attribute would replace the standard one.

    use mixtape_core::{ProviderId, TrackRef};

    use super::{GroupRadio, MAX_SEEDS, blend, pick_seeds};
    use crate::shell::screens::search::RemoteTrack;

    fn track(id: &str) -> TrackRef {
        TrackRef::new(ProviderId::YtMusic, id)
    }

    fn remote(id: &str) -> RemoteTrack {
        RemoteTrack {
            provider: ProviderId::YtMusic,
            id: id.into(),
            title: id.into(),
            artist: "A".into(),
            album: None,
            duration_ms: 1000,
            artwork_url: None,
            monogram: "T".into(),
            color: mixtape_theme::Color::BLACK,
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: None,
        }
    }

    fn ids(tracks: Vec<TrackRef>) -> Vec<String> {
        tracks.into_iter().map(|t| t.id).collect()
    }

    fn mixed(
        radios: &[&[&str]],
        known: &[&str],
        count: usize,
    ) -> Vec<String> {
        let radios: Vec<Vec<RemoteTrack>> =
            radios.iter().map(|r| r.iter().map(|i| remote(i)).collect()).collect();
        let known = known.iter().map(|s| (*s).to_owned()).collect();
        blend(&radios, &known, count).into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn every_participant_gives_a_seed_before_anyone_gives_two() {
        let people = [vec![track("a1"), track("a2")], vec![track("b1")], vec![track("c1")]];
        assert_eq!(ids(pick_seeds(&people)), ["a1", "b1", "c1", "a2"]);
    }

    #[test]
    fn seeds_are_limited_and_not_repeated() {
        let people = [vec![track("x"), track("y")], vec![track("x"), track("z")]];
        assert_eq!(ids(pick_seeds(&people)), ["x", "z", "y"]);
        let many: Vec<Vec<TrackRef>> = (0..9).map(|i| vec![track(&i.to_string())]).collect();
        assert_eq!(pick_seeds(&many).len(), MAX_SEEDS);
        assert!(pick_seeds(&[]).is_empty());
    }

    #[test]
    fn shared_tastes_come_first_then_each_in_turn() {
        let out = mixed(&[&["a", "b", "shared"], &["c", "shared", "d"]], &[], 10);
        assert_eq!(out, ["shared", "a", "c", "b", "d"]);
    }

    #[test]
    fn known_tracks_and_repeats_are_left_out() {
        let out = mixed(&[&["q", "a", "a"], &["b"]], &["q"], 10);
        assert_eq!(out, ["b", "a"]);
        assert_eq!(mixed(&[&["a", "b", "c"]], &[], 2), ["a", "b"]);
        assert!(mixed(&[], &[], 5).is_empty());
    }

    #[test]
    fn a_proposal_is_remembered_once_newest_first() {
        let mut radio = GroupRadio::default();
        let who = mixtape_p2p::Identity::generate().user();
        for i in ["a", "b", "a"] {
            radio.remember(who, track(i));
        }
        assert_eq!(ids(radio.proposed[&who].clone()), ["a", "b"]);
    }
}
