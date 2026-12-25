//! What runs once a profile is chosen. A profile's data is read once: switching profile
//! starts the application again, as in the desktop one.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_audio::Player;
use mixtape_engine::{
    Ask, Controller, Desk, Follow, Importer, Listener, Output, Playlists, RADIO_BATCH,
    RadioRequest, Services, Session, Watcher,
};
use mixtape_userdata::settings::NetworkSettings;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::lastfm::Lastfm;
use crate::listen::ListenState;

/// Event carrying each new playback state.
const STATE_EVENT: &str = "state";
/// Event telling that playlists or peers changed.
const PLAYLISTS_EVENT: &str = "playlists";
/// Event carrying something worth a notification.
const NOTICE_EVENT: &str = "notice";
/// Event carrying the listening session, its invitations and the friends.
const LISTEN_EVENT: &str = "listen";
/// Event carrying what happened to a listening session.
const LISTEN_NOTICE_EVENT: &str = "listen-notice";
/// Event telling that Last.fm no longer accepts the account.
const LASTFM_LOST_EVENT: &str = "lastfm-lost";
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
    pub importer: Arc<Importer>,
    pub listener: Arc<Listener>,
    pub lastfm: Arc<Lastfm>,
    /// The code shown to pair a phone.
    pub pairing: crate::pairing::Slot,
    /// Cancels the Spotify sign-in being waited for.
    pub spotify_sign_in: Arc<Mutex<Option<Arc<AtomicBool>>>>,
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

    let lastfm = Arc::new(Lastfm::default());
    lastfm.apply(&desk.settings());
    let running = Running {
        session,
        services,
        desk,
        sharing,
        importer: Arc::new(Importer::load()),
        listener: Arc::default(),
        lastfm,
        pairing: crate::pairing::Slot::default(),
        spotify_sign_in: Arc::default(),
    };
    // An import cut off by closing the application goes on.
    crate::import::resume(&running);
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
        let mut listening = ListenState::default();
        let mut guest = false;
        loop {
            thread::sleep(TICK);
            let mut noticed = Follow::default();
            self.session.act(|c| {
                let job = c.tick();
                noticed = self.desk.follow(c);
                job
            });
            #[cfg(mobile)]
            if let Some(app) = APP.get() {
                controls.follow(app, &self.session.snapshot());
            }
            #[cfg(desktop)]
            if let Some(app) = APP.get() {
                crate::system::follow(app, self.session.snapshot());
            }
            if let Some((track, at)) = &noticed.started {
                self.lastfm.now_playing(track, *at);
            }
            if let Some(listen) = &noticed.listened {
                self.lastfm.listened(listen);
            }
            if let Sharing::Ready(p) = read(&self.sharing) {
                for notice in self.listener.tick(&p, &self.session) {
                    emit(LISTEN_NOTICE_EVENT, notice);
                }
                if ticks.is_multiple_of(4) {
                    let next = crate::listen::state_of(&p, &self.listener);
                    guest = next.is_guest();
                    if next != listening {
                        emit(LISTEN_EVENT, next.clone());
                        listening = next;
                    }
                }
            }
            if ticks.is_multiple_of(4)
                && let Sharing::Ready(p) = read(&self.sharing)
                && let Some(wanted) = self.listener.group_radio_wanted(&p, &self.session)
            {
                let running = self.clone();
                thread::spawn(move || running.group_radio(&p, wanted));
            }
            if ticks.is_multiple_of(4) && self.lastfm.session_lost() {
                self.lastfm.forget();
                let _ = self.desk.update_settings(|s| s.lastfm.enabled = false);
                emit(LASTFM_LOST_EVENT, ());
            }
            // A guest plays what the host plays: no radio of their own. The group radio takes
            // the place of the host's.
            if let Some(seed) = noticed.radio.filter(|_| !guest && !self.listener.group_radio()) {
                let services = read(&self.services);
                let (session, desk) = (self.session.clone(), self.desk.clone());
                thread::spawn(move || {
                    let mut queue = Vec::new();
                    session.act(|c| {
                        queue = c.tracks().to_vec();
                        None
                    });
                    // Nothing found, even among the favorites: it is asked again later.
                    let found = services.next_up(&seed, &queue, &desk.tastes(), RADIO_BATCH);
                    desk.proposed(&found);
                    session.act(|c| c.fill(found));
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

    /// Asks for the radio of each seed and puts the best of them in the shared queue.
    fn group_radio(
        &self,
        playlists: &Playlists,
        wanted: RadioRequest,
    ) {
        let services = read(&self.services);
        // A seed without similar tracks is left out.
        let radios = wanted.seeds.iter().filter_map(|seed| services.similar(seed).ok()).collect();
        if let Some(notice) =
            self.listener.group_radio_found(playlists, &self.session, wanted, radios)
        {
            emit(LISTEN_NOTICE_EVENT, notice);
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

    /// Does what was asked of the player, or passes it on to the host of the session.
    pub fn control(
        &self,
        ask: Ask,
    ) {
        if self.intercepted(&ask) {
            return;
        }
        self.session.act(|c| match ask {
            Ask::Toggle => c.toggle(),
            Ask::Play if !c.is_playing() => c.toggle(),
            Ask::Pause if c.is_playing() => c.toggle(),
            Ask::Play | Ask::Pause => None,
            Ask::Next => c.skip_next(),
            Ask::Previous => c.skip_previous(),
            Ask::Seek(ms) => {
                c.seek(ms);
                None
            }
            Ask::Pick(track) => c.play_list(vec![track], 0),
            Ask::Add(track) => c.enqueue(track),
        });
    }

    /// `true` when the request went to the host instead of the player here.
    pub fn intercepted(
        &self,
        ask: &Ask,
    ) -> bool {
        self.playlists().is_ok_and(|p| self.listener.intercept(&p, &self.session, ask))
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

fn emit<T: Serialize + Clone>(
    event: &str,
    payload: T,
) {
    if let Some(app) = APP.get() {
        // Fails only when the window is closing.
        let _ = app.emit(event, payload);
    }
}
