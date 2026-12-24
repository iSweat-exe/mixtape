//! Group radio: during a session, the host's queue is refilled from the tastes of everyone
//! listening.
//!
//! Each participant is represented by tracks already known about them: those they proposed or
//! added. The radios of a few of these are mixed, tracks several radios agree on first.
//! Nothing new is asked of the other devices.

use std::collections::HashMap;

use mixtape_core::TrackRef;
use mixtape_p2p::ListenView;
use mixtape_share::PublicKey;

use crate::{ListenNotice, Listener, Playlists, Session, Snapshot, TrackDto};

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
pub(crate) struct GroupRadio {
    on: bool,
    busy: bool,
    retry_after_ms: u64,
    /// Tracks each guest proposed during the session, newest first.
    proposed: HashMap<PublicKey, Vec<TrackRef>>,
}

impl GroupRadio {
    pub(crate) fn remember(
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

/// What the group radio looks for: the caller asks a service for the radio of each seed and
/// gives the answers to [`Listener::group_radio_found`].
#[derive(Debug)]
pub struct RadioRequest {
    pub seeds: Vec<TrackRef>,
    session: String,
    listeners: usize,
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
            let free = tracks.iter().skip(round).find(|t| !seeds.iter().any(|s| s.same_track(t)));
            if let Some(t) = free {
                seeds.push(t.clone());
            }
        }
    }
    seeds
}

/// Mixes the radios: tracks found in several come first, then each radio in turn. Tracks
/// already `known` are left out.
fn blend(
    radios: &[Vec<TrackRef>],
    known: &[TrackRef],
    count: usize,
) -> Vec<TrackRef> {
    // (track, radios holding it), in order of first appearance, turn by turn.
    let mut found: Vec<(&TrackRef, Vec<usize>)> = Vec::new();
    let longest = radios.iter().map(Vec::len).max().unwrap_or(0);
    for rank in 0..longest {
        for (radio, tracks) in radios.iter().enumerate() {
            let Some(track) = tracks.get(rank) else {
                continue;
            };
            if known.iter().any(|k| k.same_track(track)) {
                continue;
            }
            match found.iter_mut().find(|(t, _)| t.same_track(track)) {
                Some((_, holders)) if !holders.contains(&radio) => holders.push(radio),
                Some(_) => {}
                None => found.push((track, vec![radio])),
            }
        }
    }
    // Stable: tracks held by as many radios keep their turn-by-turn order.
    found.sort_by_key(|(_, holders)| std::cmp::Reverse(holders.len()));
    found.into_iter().take(count).map(|(t, _)| t.clone()).collect()
}

fn queue_of(state: &Snapshot) -> Vec<TrackRef> {
    state.queue.iter().filter_map(TrackDto::to_ref).collect()
}

/// What is known of each participant's taste, newest first.
fn tastes(
    radio: &GroupRadio,
    playlists: &Playlists,
    state: &Snapshot,
    view: &ListenView,
) -> Vec<Vec<TrackRef>> {
    let friends = playlists.service().node().friends();
    view.participants
        .iter()
        .map(|p| {
            if p.is_me {
                // The host's own: what is playing and what was played before it.
                let end = state.current.map_or(0, |i| i + 1);
                return state.queue.iter().take(end).rev().filter_map(TrackDto::to_ref).collect();
            }
            let mut tracks = radio.proposed.get(&p.user).cloned().unwrap_or_default();
            if let Some(f) = friends.iter().find(|f| f.user == p.user) {
                tracks.extend(f.added.iter().map(|a| a.track.clone()));
            }
            tracks
        })
        .filter(|tracks: &Vec<TrackRef>| !tracks.is_empty())
        .collect()
}

fn hosting(
    playlists: &Playlists,
    session: &str,
) -> bool {
    let view = playlists.service().node().listening();
    view.is_some_and(|v| v.am_host && v.id.to_string() == session)
}

impl Listener {
    pub fn group_radio(&self) -> bool {
        self.radio().on
    }

    pub fn set_group_radio(
        &self,
        on: bool,
    ) {
        let mut radio = self.radio();
        radio.on = on;
        radio.retry_after_ms = 0;
    }

    /// What to look for when the host's queue runs low, or nothing.
    pub fn group_radio_wanted(
        &self,
        playlists: &Playlists,
        player: &Session,
    ) -> Option<RadioRequest> {
        {
            let radio = self.radio();
            if !radio.on || radio.busy || crate::listening::now_ms() < radio.retry_after_ms {
                return None;
            }
        }
        let view = playlists.service().node().listening().filter(|v| v.am_host)?;
        let state = player.snapshot();
        let upcoming = state.queue.len().saturating_sub(state.current? + 1);
        if upcoming >= LOW_QUEUE {
            return None;
        }
        let mut radio = self.radio();
        let people = tastes(&radio, playlists, &state, &view);
        let seeds = pick_seeds(&people);
        if seeds.is_empty() {
            return None;
        }
        radio.busy = true;
        Some(RadioRequest { seeds, session: view.id.to_string(), listeners: people.len() })
    }

    /// The radios of the seeds, as the service gave them: the queue takes the best of them.
    pub fn group_radio_found(
        &self,
        playlists: &Playlists,
        player: &Session,
        request: RadioRequest,
        radios: Vec<Vec<TrackRef>>,
    ) -> Option<ListenNotice> {
        self.radio().busy = false;
        // Turned off, session over or handed over while the service was being asked.
        if !self.group_radio() || !hosting(playlists, &request.session) {
            return None;
        }
        let fresh = blend(&radios, &queue_of(&player.snapshot()), ADDED);
        if fresh.is_empty() {
            self.radio().retry_after_ms = crate::listening::now_ms() + RETRY_MS;
            return Some(ListenNotice::RadioEmpty);
        }
        let count = fresh.len();
        player.act(|c| {
            c.append(fresh, count);
            None
        });
        Some(ListenNotice::Radio { count, people: request.listeners })
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::ProviderId;

    use super::*;

    fn track(id: &str) -> TrackRef {
        TrackRef::new(ProviderId::YtMusic, id)
    }

    fn ids(tracks: Vec<TrackRef>) -> Vec<String> {
        tracks.into_iter().map(|t| t.id).collect()
    }

    fn mixed(
        radios: &[&[&str]],
        known: &[&str],
        count: usize,
    ) -> Vec<String> {
        let radios: Vec<Vec<TrackRef>> =
            radios.iter().map(|r| r.iter().map(|i| track(i)).collect()).collect();
        let known: Vec<TrackRef> = known.iter().map(|i| track(i)).collect();
        ids(blend(&radios, &known, count))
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
        assert_eq!(mixed(&[&["q", "a", "a"], &["b"]], &["q"], 10), ["b", "a"]);
        assert_eq!(mixed(&[&["a", "b", "c"]], &[], 2), ["a", "b"]);
        assert!(mixed(&[], &[], 5).is_empty());
    }

    #[test]
    fn a_proposal_is_remembered_once_newest_first() {
        let mut radio = GroupRadio::default();
        let who = mixtape_share::Identity::generate().user();
        for i in ["a", "b", "a"] {
            radio.remember(who, track(i));
        }
        assert_eq!(ids(radio.proposed[&who].clone()), ["a", "b"]);
    }
}
