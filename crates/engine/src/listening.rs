//! Listening together: the host publishes what it plays, each guest plays the same track with
//! their own account and catches up on the position. The transport and the rights are in
//! `mixtape-p2p`; this is what connects them to the player.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_core::TrackRef;
use mixtape_p2p::{Event, ListenView};
use mixtape_share::listen::track_key;
use mixtape_share::{
    Command, GuestRights, ListenInvite, ListenStatus, PlaybackState, PublicKey, Track,
};
use serde::Serialize;

use crate::group_radio::GroupRadio;
use crate::{Playlists, Session, Snapshot, TrackDto};

/// Gap with the host beyond which a guest seeks.
const DRIFT_SEEK_MS: i64 = 350;
/// Gap that, despite several seeks, means this device cannot keep up.
const DRIFT_BAD_MS: i64 = 1000;
/// Time left to the player between two seeks.
const SEEK_COOLDOWN_MS: u64 = 2500;
/// Delay before going back to the host's track, for a guest who left it.
const REFOLLOW_MS: u64 = 3000;
const LINK_TTL: Duration = Duration::from_secs(6 * 3600);
/// Upcoming tracks the guests see and vote on.
const UPCOMING: usize = 5;

pub(crate) fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RightsDto {
    pub pause: bool,
    pub skip: bool,
    pub add: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantDto {
    pub user: String,
    pub name: String,
    /// `listening`, `buffering`, `paused` or `drifted`.
    pub status: &'static str,
    pub offset_ms: Option<i64>,
    pub me: bool,
    pub host: bool,
    /// Plays the track through another service than the host's.
    pub substitute: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingDto {
    pub track: TrackDto,
    /// What a vote names.
    pub key: String,
    pub votes: usize,
    pub voted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenDto {
    pub title: String,
    pub am_host: bool,
    pub connected: bool,
    /// Guests may pause and change track.
    pub shared_control: bool,
    pub my_rights: RightsDto,
    pub upcoming: Vec<UpcomingDto>,
    pub participants: Vec<ParticipantDto>,
    /// Someone probably runs another version.
    pub unreadable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenInviteDto {
    pub session: String,
    pub title: String,
    pub host: String,
    /// The key of the host.
    pub host_user: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FriendDto {
    pub user: String,
    pub name: String,
    pub online: bool,
}

/// Something the person should be told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ListenNotice {
    Invited {
        name: String,
        title: String,
    },
    Ended,
    Host,
    /// The group radio added tracks for this many people.
    Radio {
        count: usize,
        people: usize,
    },
    RadioEmpty,
}

fn status_name(status: ListenStatus) -> &'static str {
    match status {
        ListenStatus::Listening => "listening",
        ListenStatus::Buffering => "buffering",
        ListenStatus::Paused => "paused",
        ListenStatus::Drifted => "drifted",
    }
}

fn short(user: &PublicKey) -> String {
    user.to_string().chars().take(8).collect()
}

fn rights_dto(r: GuestRights) -> RightsDto {
    RightsDto { pause: r.pause, skip: r.skip, add: r.add }
}

fn rights(shared_control: bool) -> GuestRights {
    if shared_control { GuestRights::ALL } else { GuestRights::HOST_ONLY }
}

fn dto(view: &ListenView) -> ListenDto {
    ListenDto {
        title: view.title.clone(),
        am_host: view.am_host,
        connected: view.connected,
        shared_control: view.rights.pause && view.rights.skip,
        my_rights: rights_dto(view.my_rights),
        upcoming: view
            .upcoming
            .iter()
            .map(|u| UpcomingDto {
                track: TrackDto::from(&u.track),
                key: track_key(&u.track),
                votes: u.votes,
                voted: u.voted_by_me,
            })
            .collect(),
        participants: view
            .participants
            .iter()
            .map(|p| ParticipantDto {
                user: p.user.to_string(),
                name: p.pseudo.clone().unwrap_or_else(|| short(&p.user)),
                status: status_name(p.status),
                offset_ms: p.offset_ms,
                me: p.is_me,
                host: p.is_host,
                substitute: p.substitute,
            })
            .collect(),
        unreadable: view.unreadable,
    }
}

impl Playlists {
    /// Starts a session and invites the friends who are reachable.
    pub fn listen_start(
        &self,
        title: &str,
        shared_control: bool,
        friends: &[String],
    ) -> Result<(), String> {
        let service = self.service();
        let node = service.node();
        service
            .block_on(node.start_listening(title, None, rights(shared_control)))
            .map_err(|e| e.to_string())?;
        for wanted in friends {
            if let Some(f) = node.friends().into_iter().find(|f| &f.user.to_string() == wanted) {
                // A friend who went offline meanwhile can still be sent the link.
                let _ = node.invite_to_listen(f.user);
            }
        }
        Ok(())
    }

    /// Joins from a `mixtape://listen/…` link. Blocking.
    pub fn listen_join(
        &self,
        link: &str,
    ) -> Result<(), String> {
        let service = self.service();
        service
            .block_on(service.node().join_listening_link(link.trim()))
            .map_err(|e| e.to_string())
    }

    fn invite_of(
        &self,
        session: &str,
    ) -> Option<ListenInvite> {
        self.service()
            .node()
            .listen_invites()
            .into_iter()
            .find(|i| i.session.to_string() == session)
    }

    /// Accepts an invitation received from a friend. Blocking.
    pub fn listen_accept(
        &self,
        session: &str,
    ) -> Result<(), String> {
        let invite = self.invite_of(session).ok_or("this invitation is gone")?;
        let service = self.service();
        service
            .block_on(service.node().join_listening(invite))
            .map_err(|e| e.to_string())
    }

    pub fn listen_decline(
        &self,
        session: &str,
    ) {
        if let Some(invite) = self.invite_of(session) {
            self.service().node().decline_listen_invite(&invite.session);
        }
    }

    pub fn listen_invites(&self) -> Vec<ListenInviteDto> {
        self.service()
            .node()
            .listen_invites()
            .into_iter()
            .map(|i| ListenInviteDto {
                session: i.session.to_string(),
                title: i.title,
                host_user: i.host_user.to_string(),
                host: i.host_pseudo.unwrap_or_else(|| short(&i.host_user)),
            })
            .collect()
    }

    pub fn listen_view(&self) -> Option<ListenDto> {
        self.service().node().listening().map(|v| dto(&v))
    }

    pub fn listen_leave(&self) {
        self.service().node().leave_listening();
    }

    /// The link to send, for the host. Blocking.
    pub fn listen_link(&self) -> Result<String, String> {
        let service = self.service();
        let link = service.node().listen_link(LINK_TTL).map_err(|e| e.to_string())?;
        let scheme = mixtape_share::listen::LISTEN_SCHEME;
        Ok(service.block_on(service.node().shorten(scheme, link, LINK_TTL)))
    }

    pub fn listen_set_shared(
        &self,
        shared_control: bool,
    ) {
        self.service().node().set_listen_rights(rights(shared_control));
    }

    pub fn listen_transfer(
        &self,
        user: &str,
    ) -> Result<(), String> {
        let node = self.service().node();
        let view = node.listening().ok_or("no session")?;
        let to = view
            .participants
            .iter()
            .find(|p| p.user.to_string() == user)
            .ok_or("this participant is no longer there")?;
        node.transfer_host(to.user).map_err(|e| e.to_string())
    }

    pub fn listen_vote(
        &self,
        key: &str,
    ) -> Result<(), String> {
        self.service()
            .node()
            .listen_command(Command::Vote(key.to_owned()))
            .map_err(|e| e.to_string())
    }

    pub fn friends(&self) -> Vec<FriendDto> {
        self.service()
            .node()
            .friends()
            .into_iter()
            .map(|f| FriendDto {
                user: f.user.to_string(),
                name: f.pseudo.clone().unwrap_or_else(|| short(&f.user)),
                online: f.online(),
            })
            .collect()
    }
}

/// What a person asks of the player during a session.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Toggle,
    Play,
    Pause,
    Next,
    Previous,
    Seek(u64),
    /// A track picked here.
    Pick(TrackRef),
    /// A track added to the queue.
    Add(TrackRef),
}

#[derive(Default)]
struct Following {
    was_host: Option<bool>,
    track: Option<String>,
    since_ms: u64,
    last_seek_ms: u64,
    seeks: Vec<u64>,
    resync: bool,
    published: Option<(Option<PlaybackState>, Vec<String>)>,
}

/// Keeps the player in step with the session. To be called a few times per second.
#[derive(Default)]
pub struct Listener {
    following: Mutex<Following>,
    radio: Mutex<GroupRadio>,
}

impl std::fmt::Debug for Listener {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("Listener")
    }
}

fn current(state: &Snapshot) -> Option<TrackRef> {
    state.queue.get(state.current?)?.to_ref()
}

fn toggle(player: &Session) {
    player.act(|c| c.toggle());
}

impl Listener {
    fn state(&self) -> MutexGuard<'_, Following> {
        self.following.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn radio(&self) -> MutexGuard<'_, GroupRadio> {
        self.radio.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Handles what a guest asks for: it becomes a request to the host. `false` when the
    /// player is to do it itself (no session, or hosting).
    pub fn intercept(
        &self,
        playlists: &Playlists,
        player: &Session,
        ask: &Ask,
    ) -> bool {
        let node = playlists.service().node();
        let Some(view) = node.listening().filter(|v| !v.am_host) else {
            return false;
        };
        let playing = player.snapshot().playing;
        let command = match ask {
            Ask::Toggle if playing => Some(Command::Pause),
            Ask::Toggle => Some(Command::Resume),
            Ask::Play => Some(Command::Resume),
            Ask::Pause => Some(Command::Pause),
            Ask::Next => Some(Command::Skip),
            Ask::Previous => Some(Command::Previous),
            Ask::Seek(ms) => Some(Command::Seek(*ms)),
            // Without the right to change track, the pick is a proposal.
            Ask::Pick(track) if !track.provider.is_shareable() => None,
            Ask::Pick(track) if view.my_rights.skip => Some(Command::Play(Track(track.clone()))),
            Ask::Pick(track) | Ask::Add(track) => {
                track.provider.is_shareable().then(|| Command::Add(Track(track.clone())))
            }
        };
        if let Some(command) = command.filter(|c| view.my_rights.allows(c)) {
            // Refused or lost: the next tick brings this device back to the host's state.
            let _ = node.listen_command(command);
            if matches!(ask, Ask::Seek(_)) {
                self.state().resync = true;
            }
        }
        true
    }

    /// Follows the session: what arrived from others, then publish or catch up.
    pub fn tick(
        &self,
        playlists: &Playlists,
        player: &Session,
    ) -> Vec<ListenNotice> {
        let service = playlists.service();
        let node = service.node();
        let mut notices = Vec::new();
        for event in service.take_events() {
            match event {
                Event::ListenCommand { from, cmd, .. } => {
                    if let Command::Play(t) | Command::Add(t) = &cmd {
                        self.radio().remember(from, t.0.clone());
                    }
                    apply(player, cmd);
                }
                Event::ListenResync => self.state().resync = true,
                Event::ListenEnded => {
                    *self.state() = Following::default();
                    *self.radio() = GroupRadio::default();
                    notices.push(ListenNotice::Ended);
                }
                Event::ListenInvited(invite) => notices.push(ListenNotice::Invited {
                    name: invite.host_pseudo.unwrap_or_else(|| short(&invite.host_user)),
                    title: invite.title,
                }),
                _ => {}
            }
        }
        let Some(view) = node.listening() else {
            let mut state = self.state();
            if state.was_host.is_some() {
                *state = Following::default();
                *self.radio() = GroupRadio::default();
            }
            return notices;
        };
        let became_host = {
            let mut state = self.state();
            let became = view.am_host && state.was_host == Some(false);
            state.was_host = Some(view.am_host);
            became
        };
        if became_host {
            take_over(player, &view);
            self.state().published = None;
            notices.push(ListenNotice::Host);
        }
        if view.am_host {
            self.publish(playlists, player, &view);
        } else {
            self.follow(playlists, player, &view);
        }
        notices
    }

    fn publish(
        &self,
        playlists: &Playlists,
        player: &Session,
        view: &ListenView,
    ) {
        let node = playlists.service().node();
        apply_votes(player, view);
        let state = player.snapshot();
        let now = now_ms();
        let heard = current(&state).map(|mut track| {
            if let Some(duration) = state.duration_ms {
                track.duration_ms = u32::try_from(duration).ok().or(track.duration_ms);
            }
            PlaybackState {
                track: Track(track),
                playing: state.playing && !state.loading,
                position_ms: state.position_ms,
                at_ms: now,
            }
        });
        let upcoming: Vec<TrackRef> = state
            .current
            .map(|i| {
                state
                    .queue
                    .iter()
                    .skip(i + 1)
                    .take(UPCOMING)
                    .filter_map(TrackDto::to_ref)
                    .collect()
            })
            .unwrap_or_default();
        let keys: Vec<String> = upcoming.iter().map(track_key).collect();
        let status = match &heard {
            Some(h) if h.playing => ListenStatus::Listening,
            _ => ListenStatus::Paused,
        };
        let via = current(&state)
            .map(|t| state.via.clone().unwrap_or_else(|| t.provider.as_str().to_owned()));
        node.report_listen_status(status, Some(0), via, false);
        let mut following = self.state();
        if changed(following.published.as_ref(), heard.as_ref(), &keys, now) {
            node.publish_playback(heard.clone(), upcoming);
            following.published = Some((heard, keys));
        }
    }

    fn follow(
        &self,
        playlists: &Playlists,
        player: &Session,
        view: &ListenView,
    ) {
        let node = playlists.service().node();
        let Some(host) = view.now.clone() else {
            node.report_listen_status(ListenStatus::Paused, None, None, false);
            return;
        };
        let wanted = host.track.0.clone();
        let key = track_key(&wanted);
        let state = player.snapshot();
        let now = now_ms();
        if !current(&state).is_some_and(|t| t.same_track(&wanted)) {
            let start = {
                let mut f = self.state();
                let start = f.track.as_deref() != Some(&key)
                    || now.saturating_sub(f.since_ms) > REFOLLOW_MS;
                if start {
                    f.track = Some(key);
                    f.since_ms = now;
                    f.last_seek_ms = 0;
                    f.seeks.clear();
                }
                start
            };
            if start {
                player.act(|c| c.play_shared(wanted));
            }
            node.report_listen_status(ListenStatus::Buffering, None, None, false);
            return;
        }
        let substitute = state.via.is_some();
        let via = Some(state.via.clone().unwrap_or_else(|| wanted.provider.as_str().to_owned()));
        if state.loading {
            node.report_listen_status(ListenStatus::Buffering, None, via, substitute);
            return;
        }
        if host.playing != state.playing {
            toggle(player);
        }
        let Some(expected) = view.expected_position_ms() else {
            // No ping answered yet: the track is there, the position cannot be aligned.
            let status = if host.playing { ListenStatus::Listening } else { ListenStatus::Paused };
            node.report_listen_status(status, None, via, substitute);
            return;
        };
        let step = {
            let mut f = self.state();
            let force = std::mem::take(&mut f.resync);
            let Following { last_seek_ms, seeks, .. } = &mut *f;
            let at = Position {
                expected,
                local: state.position_ms,
                playing: host.playing,
                now,
            };
            catch_up(at, force, last_seek_ms, seeks)
        };
        if let Some(target) = step.seek_to {
            player.act(|c| {
                c.seek(target);
                None
            });
        }
        node.report_listen_status(step.status, Some(step.drift), via, substitute);
    }
}

/// Whether the host has something new to tell.
fn changed(
    before: Option<&(Option<PlaybackState>, Vec<String>)>,
    state: Option<&PlaybackState>,
    upcoming: &[String],
    now: u64,
) -> bool {
    let Some((old, old_upcoming)) = before else {
        return true;
    };
    old_upcoming != upcoming
        || match (old, state) {
            (None, None) => false,
            (Some(a), Some(b)) => {
                a.track != b.track
                    || a.playing != b.playing
                    || a.position_at(now).abs_diff(b.position_ms) > 1500
            }
            _ => true,
        }
}

/// A guest's request, already checked against its rights by the node.
fn apply(
    player: &Session,
    command: Command,
) {
    let playing = player.snapshot().playing;
    match command {
        Command::Pause if playing => toggle(player),
        Command::Resume if !playing => toggle(player),
        Command::Pause | Command::Resume | Command::Vote(_) => {}
        Command::Skip => player.act(|c| c.skip_next()),
        Command::Previous => player.act(|c| c.skip_previous()),
        Command::Seek(ms) => player.act(|c| {
            c.seek(ms);
            None
        }),
        Command::Play(t) if t.0.provider.is_shareable() => {
            player.act(|c| c.play_list(vec![t.0], 0));
        }
        Command::Add(t) if t.0.provider.is_shareable() => player.act(|c| c.enqueue(t.0)),
        Command::Play(_) | Command::Add(_) => {}
    }
}

/// The most voted track goes first.
fn apply_votes(
    player: &Session,
    view: &ListenView,
) {
    let Some(best) = view
        .upcoming
        .iter()
        .enumerate()
        .filter(|(_, u)| u.votes > 0)
        .max_by_key(|(i, u)| (u.votes, std::cmp::Reverse(*i)))
        .map(|(_, u)| track_key(&u.track))
    else {
        return;
    };
    let state = player.snapshot();
    let Some(current) = state.current else { return };
    let first = current + 1;
    let from = state
        .queue
        .iter()
        .enumerate()
        .skip(first)
        .find(|(_, t)| t.to_ref().is_some_and(|t| track_key(&t) == best))
        .map(|(i, _)| i);
    if let Some(from) = from.filter(|&from| from != first) {
        player.act(|c| {
            c.move_track(from, first);
            None
        });
    }
}

/// The host role moved here: the shared queue becomes ours.
fn take_over(
    player: &Session,
    view: &ListenView,
) {
    player.act(|c| {
        c.clear_upcoming();
        None
    });
    for upcoming in &view.upcoming {
        player.act(|c| c.enqueue(upcoming.track.clone()));
    }
}

/// What a guest must do to stay in step with the host.
#[derive(Debug, PartialEq, Eq)]
struct CatchUp {
    /// Lead (+) or lag (−) against the expected position, in ms.
    drift: i64,
    seek_to: Option<u64>,
    status: ListenStatus,
}

/// Where a guest stands against the host, at a given time.
#[derive(Debug, Clone, Copy)]
struct Position {
    expected: u64,
    local: u64,
    playing: bool,
    now: u64,
}

/// Seeks when the gap is too large (or on request), at most once per cooldown; "drifted"
/// when the gap stays large despite several recent seeks.
fn catch_up(
    at: Position,
    force: bool,
    last_seek_ms: &mut u64,
    seeks: &mut Vec<u64>,
) -> CatchUp {
    let Position { expected, local, playing, now } = at;
    let drift = local as i64 - expected as i64;
    let mut seek_to = None;
    if (force || drift.abs() > DRIFT_SEEK_MS)
        && now.saturating_sub(*last_seek_ms) > SEEK_COOLDOWN_MS
    {
        // Slightly ahead: the player needs a moment to resume after the jump.
        seek_to = Some(if playing { expected + 120 } else { expected });
        *last_seek_ms = now;
        seeks.push(now);
    }
    seeks.retain(|t| now.saturating_sub(*t) < 20_000);
    let status = if !playing {
        ListenStatus::Paused
    } else if drift.abs() > DRIFT_BAD_MS && seeks.len() >= 3 {
        ListenStatus::Drifted
    } else {
        ListenStatus::Listening
    };
    CatchUp { drift, seek_to, status }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing_at(
        local: u64,
        now: u64,
    ) -> Position {
        Position { expected: 10_000, local, playing: true, now }
    }

    #[test]
    fn a_small_gap_is_left_alone_and_a_large_one_seeks_once() {
        let (mut last, mut seeks) = (0, Vec::new());
        let r = catch_up(playing_at(10_200, 100_000), false, &mut last, &mut seeks);
        assert_eq!(r, CatchUp { drift: 200, seek_to: None, status: ListenStatus::Listening });
        let r = catch_up(playing_at(12_000, 100_000), false, &mut last, &mut seeks);
        assert_eq!(r.seek_to, Some(10_120));
        let r = catch_up(playing_at(12_000, 101_000), false, &mut last, &mut seeks);
        assert_eq!(r.seek_to, None);
    }

    #[test]
    fn seeking_without_effect_means_drifted() {
        let (mut last, mut seeks, mut now) = (0, Vec::new(), 100_000);
        let mut status = ListenStatus::Listening;
        for _ in 0..3 {
            status = catch_up(playing_at(15_000, now), false, &mut last, &mut seeks).status;
            now += SEEK_COOLDOWN_MS + 1;
        }
        assert_eq!(status, ListenStatus::Drifted);
    }

    #[test]
    fn the_passing_of_time_is_not_published() {
        let heard = |position_ms, at_ms| PlaybackState {
            track: Track(TrackRef::new(mixtape_core::ProviderId::YtMusic, "a")),
            playing: true,
            position_ms,
            at_ms,
        };
        let before = (Some(heard(0, 1_000)), Vec::new());
        assert!(!changed(Some(&before), Some(&heard(2_000, 3_000)), &[], 3_000));
        assert!(changed(Some(&before), Some(&heard(40_000, 3_000)), &[], 3_000));
        assert!(changed(None, None, &[], 0));
    }
}
