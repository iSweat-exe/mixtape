use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use crate::{Catalog, Controller, Job, Snapshot};

type Notify = Box<dyn Fn(&Snapshot) + Send + Sync>;

struct Inner {
    controller: Mutex<Controller>,
    catalog: Arc<dyn Catalog>,
    /// Last state sent, so that only changes are sent.
    sent: Mutex<Option<Snapshot>>,
    notify: Notify,
}

/// A [`Controller`] shared between threads: runs its jobs and tells the front end what changed.
#[derive(Clone)]
pub struct Session(Arc<Inner>);

impl std::fmt::Debug for Session {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("Session")
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Session {
    pub fn new(
        controller: Controller,
        catalog: Arc<dyn Catalog>,
        notify: impl Fn(&Snapshot) + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Inner {
            controller: Mutex::new(controller),
            catalog,
            sent: Mutex::new(None),
            notify: Box::new(notify),
        }))
    }

    pub fn catalog(&self) -> Arc<dyn Catalog> {
        self.0.catalog.clone()
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.0.controller).snapshot()
    }

    /// Read without publishing anything: it is asked many times a second.
    pub fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        lock(&self.0.controller).spectrum(bands)
    }

    /// Runs a command, starts the job it asks for, and publishes the new state.
    pub fn act(
        &self,
        command: impl FnOnce(&mut Controller) -> Option<Job>,
    ) {
        let job = command(&mut lock(&self.0.controller));
        self.publish();
        if let Some(job) = job {
            let session = self.clone();
            thread::spawn(move || {
                let result = session.0.catalog.resolve(&job.track);
                lock(&session.0.controller).finish(job.generation, result);
                session.publish();
            });
        }
    }

    /// To call a few times per second.
    pub fn tick(&self) {
        self.act(Controller::tick);
    }

    fn publish(&self) {
        // `sent` stays locked while sending, so that states arrive in order.
        let mut sent = lock(&self.0.sent);
        let now = self.snapshot();
        if sent.as_ref() != Some(&now) {
            (self.0.notify)(&now);
            *sent = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::sync::mpsc;
    use std::time::Duration;

    use mixtape_core::{ProviderId, TrackRef};

    use super::*;
    use crate::Resolved;

    struct Refuses;

    impl Catalog for Refuses {
        fn search(
            &self,
            _provider: ProviderId,
            _query: &str,
        ) -> Result<Vec<TrackRef>, String> {
            Ok(Vec::new())
        }

        fn resolve(
            &self,
            track: &TrackRef,
        ) -> Result<Resolved, String> {
            Err(format!("no audio for {}", track.id))
        }
    }

    #[test]
    fn a_job_is_run_and_each_change_is_sent_once() {
        let (tx, rx) = mpsc::channel();
        let session = Session::new(Controller::new(None), Arc::new(Refuses), move |s| {
            let _ = tx.send(s.clone());
        });
        session.act(|c| c.play_list(vec![TrackRef::new(ProviderId::YtMusic, "a")], 0));
        let wait = Duration::from_secs(5);
        assert!(rx.recv_timeout(wait).unwrap().loading);
        assert_eq!(rx.recv_timeout(wait).unwrap().error.as_deref(), Some("no audio for a"));
        session.tick();
        session.tick();
        assert!(rx.try_recv().is_err());
    }
}
