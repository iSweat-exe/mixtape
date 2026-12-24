//! What runs once a profile is chosen. A profile's data is read once: switching profile
//! starts the application again, as in the desktop one.

use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_audio::Player;
use mixtape_engine::{
    Controller, Desk, Output, Playlists, RADIO_BATCH, Services, Session, Watcher,
};
use mixtape_userdata::settings::NetworkSettings;
use tauri::{AppHandle, Emitter};

/// Event carrying each new playback state.
const STATE_EVENT: &str = "state";
/// Event telling that playlists or peers changed.
const PLAYLISTS_EVENT: &str = "playlists";
/// Event carrying something worth a notification.
const NOTICE_EVENT: &str = "notice";
const TICK: Duration = Duration::from_millis(250);
/// Ticks between two automatic backups: five minutes.
const BACKUP_EVERY: u32 = 4 * 60 * 5;

#[derive(Clone)]
pub enum Sharing {
    Starting,
    Ready(Arc<Playlists>),
    Failed(String),
}

#[derive(Clone)]
pub struct Running {
    pub session: Session,
    pub services: Arc<Mutex<Arc<Services>>>,
    pub desk: Arc<Desk>,
    pub sharing: Arc<Mutex<Sharing>>,
}

#[derive(Default)]
pub struct Core(OnceLock<Running>);

/// The services can be replaced (signing out): the session asks through this.
struct Current(Arc<Mutex<Arc<Services>>>);

fn read<T: Clone>(m: &Mutex<T>) -> T {
    m.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

impl mixtape_engine::Catalog for Current {
    fn search(
        &self,
        provider: mixtape_core::ProviderId,
        query: &str,
    ) -> Result<Vec<mixtape_core::TrackRef>, String> {
        read(&self.0).search(provider, query)
    }

    fn resolve(
        &self,
        track: &mixtape_core::TrackRef,
    ) -> Result<mixtape_engine::Resolved, String> {
        read(&self.0).resolve(track)
    }
}

pub fn open_output(name: Option<&str>) -> Option<Box<dyn Output>> {
    Player::open(name)
        .or_else(|_| Player::new())
        .ok()
        .map(|p| Box::new(p) as Box<dyn Output>)
}

impl Core {
    pub fn get(&self) -> Result<&Running, String> {
        self.0.get().ok_or_else(|| "no profile chosen yet".to_owned())
    }

    /// Reads the data of profile `id` and starts playback and sharing. Only once.
    pub fn open(
        &self,
        app: &AppHandle,
        id: &str,
    ) {
        self.0.get_or_init(|| start(app.clone(), id));
    }
}

fn share(
    slot: &Mutex<Sharing>,
    network: &NetworkSettings,
) {
    let next = match Playlists::start(network) {
        Ok(p) => {
            p.set_avatar(mixtape_userdata::avatars::load_mine());
            Sharing::Ready(Arc::new(p))
        }
        Err(e) => Sharing::Failed(e),
    };
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = next;
    notify_playlists();
}

fn notify_playlists() {
    if let Some(app) = APP.get() {
        // Fails only when the window is closing.
        let _ = app.emit(PLAYLISTS_EVENT, ());
    }
}

fn start(
    app: AppHandle,
    id: &str,
) -> Running {
    mixtape_core::layout::set_active_profile(id);
    let desk = Arc::new(Desk::load());
    let settings = desk.settings();
    let services = Arc::new(Mutex::new(Arc::new(Services::from_saved_session())));
    let handle = app.clone();
    let session = Session::new(
        Controller::new(open_output(settings.audio.output.as_deref())),
        Arc::new(Current(services.clone())),
        move |state| {
            // Fails only when the window is closing.
            let _ = handle.emit(STATE_EVENT, state);
        },
    );
    session.act(|c| {
        desk.resume(c);
        None
    });

    let sharing = Arc::new(Mutex::new(Sharing::Starting));
    let slot = sharing.clone();
    thread::spawn(move || share(&slot, &settings.network));

    let running = Running { session, services, desk, sharing };
    let ticking = running.clone();
    thread::spawn(move || ticking.run());
    running
}

impl Running {
    /// Stops sharing, then starts it again with the saved network settings.
    pub fn restart_sharing(&self) {
        // The old node is dropped before the new one takes its identity.
        *self.sharing.lock().unwrap_or_else(|e| e.into_inner()) = Sharing::Starting;
        notify_playlists();
        share(&self.sharing, &self.desk.settings().network);
    }

    fn run(&self) {
        let mut ticks = 0_u32;
        let mut watcher = Watcher::default();
        let mut watched = false;
        #[cfg(mobile)]
        let mut controls = crate::media::Controls::default();
        loop {
            thread::sleep(TICK);
            let mut seed = None;
            self.session.act(|c| {
                let job = c.tick();
                seed = self.desk.follow(c);
                job
            });
            #[cfg(mobile)]
            if let Some(app) = APP.get() {
                controls.follow(app, &self.session.snapshot());
            }
            if let Some(seed) = seed {
                let services = read(&self.services);
                let session = self.session.clone();
                thread::spawn(move || {
                    // Without similar tracks the music simply stops at the end.
                    if let Ok(found) = services.similar(&seed) {
                        session.act(|c| {
                            c.append(found, RADIO_BATCH);
                            None
                        });
                    }
                });
            }
            if ticks.is_multiple_of(BACKUP_EVERY) && self.desk.settings().backup.enabled {
                let running = self.clone();
                // A missing folder is reported by the button that backs up by hand.
                thread::spawn(move || crate::profile::write_backup(&running));
            }
            ticks = ticks.wrapping_add(1);
            if ticks.is_multiple_of(4)
                && let Sharing::Ready(p) = read(&self.sharing)
            {
                if !watched {
                    watched = true;
                    watcher.observe(&p.activity(), &self.desk.settings().notifications, 0);
                }
                self.watch(&p, &mut watcher);
            }
        }
    }

    /// Tells the interface what changed in the playlists, and what is worth a notification.
    fn watch(
        &self,
        playlists: &Playlists,
        watcher: &mut Watcher,
    ) {
        let changed = playlists.changed();
        if changed {
            notify_playlists();
        }
        let prefs = self.desk.settings().notifications;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        // The first reading records what was already there.
        let mut notices =
            if changed { watcher.observe(&playlists.activity(), &prefs, now) } else { Vec::new() };
        notices.extend(watcher.tick(playlists.connection(), &prefs, now));
        if let Some(app) = APP.get() {
            for notice in notices {
                // Fails only when the window is closing.
                let _ = app.emit(NOTICE_EVENT, notice);
            }
        }
    }

    pub fn services(&self) -> Arc<Services> {
        read(&self.services)
    }

    pub fn playlists(&self) -> Result<Arc<Playlists>, String> {
        match read(&self.sharing) {
            Sharing::Ready(p) => Ok(p),
            Sharing::Starting => Err("starting".to_owned()),
            Sharing::Failed(e) => Err(e),
        }
    }
}

pub static APP: OnceLock<AppHandle> = OnceLock::new();
