//! Thread that talks to Discord. The UI drops the wanted activity; the thread sends it when
//! useful: connection on demand, recovery after a cut, and at most one update every few
//! seconds (Discord limits the rate).

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::activity::Activity;
use super::transport::{self, Conn};
use super::wire::{self, Client};

/// Minimum delay between two updates (Discord: 5 per 20 seconds).
const MIN_GAP: Duration = Duration::from_secs(4);
/// First delay before retrying a connection, doubled at each failure.
const RETRY_BASE: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(60);
/// A pause longer than this is no longer listening: the activity is cleared.
pub(super) const PAUSE_CLEAR: Duration = Duration::from_secs(10 * 60);

pub(super) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the UI and the thread share.
#[derive(Debug)]
pub(super) struct Shared {
    pub state: Mutex<State>,
    pub wake: Condvar,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State::new(Instant::now())),
            wake: Condvar::new(),
        }
    }
}

#[derive(Debug)]
pub(super) struct State {
    /// Wanted activity; `None`: nothing to show.
    desired: Option<Activity>,
    /// Since when it has been this way (measures the length of a pause).
    changed_at: Instant,
    pub stop: bool,
    /// The thread has finished shutting down.
    pub stopped: bool,
}

impl State {
    fn new(now: Instant) -> Self {
        Self { desired: None, changed_at: now, stop: false, stopped: false }
    }

    /// Sets the wanted activity. `false`: it is already displayed the same way, nothing to do.
    pub fn set(
        &mut self,
        activity: Option<Activity>,
        now: Instant,
    ) -> bool {
        let same = match (&self.desired, &activity) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_as(b),
            _ => false,
        };
        if !same {
            self.desired = activity;
            self.changed_at = now;
        }
        !same
    }

    /// Activity to show now: a pause that has lasted too long has been cleared.
    fn target(
        &self,
        now: Instant,
    ) -> Option<&Activity> {
        self.desired.as_ref().filter(|a| {
            !(a.paused && now.saturating_duration_since(self.changed_at) >= PAUSE_CLEAR)
        })
    }

    fn pause_deadline(&self) -> Option<Instant> {
        self.desired
            .as_ref()
            .filter(|a| a.paused)
            .map(|_| self.changed_at + PAUSE_CLEAR)
    }
}

/// Connection to Discord and what it shows.
struct Link {
    conn: Option<Client<Conn>>,
    /// What Discord currently displays.
    shown: Option<Activity>,
    last_send: Option<Instant>,
    failures: u32,
    retry_at: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Nothing to do before this moment (`None`: until the next change).
    Wait(Option<Instant>),
    Send,
}

/// What to do now: wait, or send. Pure, so testable.
fn plan(
    target: Option<&Activity>,
    link: &Link,
    pause_deadline: Option<Instant>,
    now: Instant,
) -> Step {
    let work = match (target, &link.shown) {
        // Nothing left to show: close the remaining connection.
        (None, None) => link.conn.is_some(),
        (Some(a), Some(b)) => !a.same_as(b),
        _ => true,
    };
    if !work {
        return Step::Wait(pause_deadline.filter(|d| *d > now));
    }
    let mut at = link.last_send.map(|t| t + MIN_GAP);
    if target.is_some() && link.conn.is_none() {
        at = at.max(link.retry_at);
    }
    match at {
        Some(t) if t > now => Step::Wait(Some(t)),
        _ => Step::Send,
    }
}

enum Wake {
    Stop,
    /// Activity to show (`None`: remove everything). Boxed: it is large.
    Send(Option<Box<Activity>>),
}

/// Waits until there is something to send.
fn next(
    shared: &Shared,
    link: &Link,
) -> Wake {
    let mut state = lock(&shared.state);
    loop {
        if state.stop {
            return Wake::Stop;
        }
        let now = Instant::now();
        match plan(state.target(now), link, state.pause_deadline(), now) {
            Step::Send => return Wake::Send(state.target(now).cloned().map(Box::new)),
            Step::Wait(None) => {
                state = shared.wake.wait(state).unwrap_or_else(|e| e.into_inner());
            }
            Step::Wait(Some(until)) => {
                let left = until.saturating_duration_since(now);
                state = shared
                    .wake
                    .wait_timeout(state, left)
                    .map_or_else(|e| e.into_inner().0, |(guard, _)| guard);
            }
        }
    }
}

impl Link {
    fn new() -> Self {
        Self {
            conn: None,
            shown: None,
            last_send: None,
            failures: 0,
            retry_at: None,
        }
    }

    fn send(
        &mut self,
        target: Option<Activity>,
        application_id: &str,
    ) {
        let now = Instant::now();
        let Some(activity) = target else {
            self.retire();
            self.last_send = Some(now);
            return;
        };
        if self.conn.is_none() && !self.connect(application_id) {
            return;
        }
        let Some(conn) = self.conn.as_mut() else {
            return;
        };
        match conn.set_activity(Some(&activity)) {
            Ok(()) => self.failures = 0,
            // The connection is fine: do not loop resending the same activity.
            Err(wire::Error::Refused(message)) => {
                tracing::warn!("Discord refused the activity: {message}");
            }
            Err(e) => {
                self.fail(&e);
                return;
            }
        }
        self.shown = Some(activity);
        self.last_send = Some(now);
    }

    /// Clears the activity and closes the connection.
    fn retire(&mut self) {
        if let (Some(conn), Some(_)) = (self.conn.as_mut(), &self.shown) {
            let _ = conn.set_activity(None);
        }
        self.conn = None;
        self.shown = None;
    }

    fn connect(
        &mut self,
        application_id: &str,
    ) -> bool {
        let attempt = transport::connect()
            .map_err(wire::Error::from)
            .and_then(|stream| Client::handshake(stream, application_id));
        match attempt {
            Ok(client) => {
                tracing::info!("Discord RPC connected");
                self.conn = Some(client);
                true
            }
            Err(e) => {
                self.fail(&e);
                false
            }
        }
    }

    /// Connection lost or refused: retry after a growing delay.
    fn fail(
        &mut self,
        error: &wire::Error,
    ) {
        self.conn = None;
        self.shown = None;
        self.failures = self.failures.saturating_add(1);
        let wait = RETRY_BASE.saturating_mul(1 << (self.failures - 1).min(4)).min(RETRY_MAX);
        self.retry_at = Some(Instant::now() + wait);
        // Discord being closed is normal; a refusal (application ID) is not.
        if self.failures == 1 {
            match error {
                wire::Error::Io(_) => tracing::debug!("Discord RPC unavailable: {error}"),
                _ => tracing::warn!("Discord RPC: {error}"),
            }
        }
    }
}

/// Thread body.
pub(super) fn run(
    shared: &Shared,
    application_id: &str,
) {
    let mut link = Link::new();
    while let Wake::Send(target) = next(shared, &link) {
        link.send(target.map(|a| *a), application_id);
    }
    link.retire();
    lock(&shared.state).stopped = true;
    shared.wake.notify_all();
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn activity(details: &str) -> Activity {
        Activity {
            details: details.into(),
            state: None,
            large_image: None,
            large_text: None,
            small_image: None,
            small_text: None,
            paused: false,
            timeline: None,
            button: None,
        }
    }

    fn paused(details: &str) -> Activity {
        Activity { paused: true, ..activity(details) }
    }

    #[test]
    fn idle_without_anything_to_show() {
        let now = Instant::now();
        assert_eq!(plan(None, &Link::new(), None, now), Step::Wait(None));
    }

    #[test]
    fn first_activity_is_sent_at_once() {
        let a = activity("A");
        assert_eq!(plan(Some(&a), &Link::new(), None, Instant::now()), Step::Send);
    }

    #[test]
    fn updates_are_spaced() {
        let now = Instant::now();
        let mut link = Link::new();
        link.shown = Some(activity("A"));
        link.last_send = Some(now);
        let b = activity("B");
        assert_eq!(plan(Some(&b), &link, None, now), Step::Wait(Some(now + MIN_GAP)));
        assert_eq!(plan(Some(&b), &link, None, now + MIN_GAP), Step::Send);
    }

    #[test]
    fn failed_connection_waits_before_retrying() {
        let now = Instant::now();
        let mut link = Link::new();
        link.retry_at = Some(now + Duration::from_secs(5));
        let a = activity("A");
        assert_eq!(
            plan(Some(&a), &link, None, now),
            Step::Wait(Some(now + Duration::from_secs(5)))
        );
    }

    #[test]
    fn unchanged_activity_sends_nothing() {
        let now = Instant::now();
        let mut link = Link::new();
        link.shown = Some(activity("A"));
        let a = activity("A");
        assert_eq!(plan(Some(&a), &link, None, now), Step::Wait(None));
    }

    #[test]
    fn a_long_pause_clears_the_activity() {
        let start = Instant::now();
        let mut state = State::new(start);
        assert!(state.set(Some(paused("A")), start));
        assert!(state.target(start).is_some());
        assert_eq!(state.pause_deadline(), Some(start + PAUSE_CLEAR));
        assert!(state.target(start + PAUSE_CLEAR).is_none());
        // Playback resumed: the activity comes back and the pause no longer counts.
        assert!(state.set(Some(activity("A")), start + PAUSE_CLEAR));
        assert!(state.target(start + PAUSE_CLEAR).is_some());
        assert_eq!(state.pause_deadline(), None);
    }

    #[test]
    fn setting_the_same_activity_is_not_a_change() {
        let now = Instant::now();
        let mut state = State::new(now);
        assert!(!state.set(None, now));
        assert!(state.set(Some(activity("A")), now));
        assert!(!state.set(Some(activity("A")), now));
        assert!(state.set(None, now));
    }
}
