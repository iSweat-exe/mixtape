//! Moteur de lecture du bureau : un thread de décodage et un flux de sortie cpal, reliés
//! par un tampon circulaire sans verrou (rtrb).
//!
//! Le rappel audio ne fait qu'une chose : copier le tampon vers la carte son en
//! appliquant le volume. Pause, vidage après un déplacement et position passent
//! par des atomiques, pour ne jamais bloquer le thread temps réel.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::status::{PlaybackState, PlayerEvent, Status};
use crate::{Decoder, Error, SourceSpec, TrackInfo};

enum Command {
    Load { spec: SourceSpec, load_id: u64, paused: bool },
    Seek(Duration),
    Stop,
}

struct Shared {
    volume: AtomicU32,
    paused: AtomicBool,
    flush: AtomicBool,
    frames_played: AtomicU64,
    shutdown: AtomicBool,
    status: Mutex<Status>,
    /// Position de départ (après chargement ou déplacement), en secondes × 1e6.
    base_micros: AtomicU64,
    rate: u32,
    /// Dernières valeurs mono envoyées à la sortie (avant le volume), en
    /// anneau, pour les visualiseurs. Écrit par le rappel audio sans verrou.
    tap: Box<[AtomicU32]>,
    tap_pos: AtomicUsize,
}

/// Taille de l'anneau de capture (puissance de deux, au moins une fenêtre d'analyse).
const TAP_LEN: usize = 4096;

impl Shared {
    fn set_state(
        &self,
        state: PlaybackState,
    ) {
        self.status.lock().unwrap_or_else(|e| e.into_inner()).state = state;
    }
}

/// Lecteur audio. Bon marché à cloner ; le dernier clone détruit arrête les threads.
#[derive(Clone)]
pub struct Player {
    inner: Arc<PlayerInner>,
}

struct PlayerInner {
    shared: Arc<Shared>,
    commands: Sender<Command>,
    events: Mutex<Receiver<PlayerEvent>>,
    next_load: AtomicU64,
}

impl Drop for PlayerInner {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Relaxed);
        let _ = self.commands.send(Command::Stop);
    }
}

impl std::fmt::Debug for Player {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Player")
            .field("rate", &self.inner.shared.rate)
            .finish_non_exhaustive()
    }
}

/// Environ 0,5 s de son d'avance entre le décodage et la carte son.
const BUFFER_SECONDS: f32 = 0.5;

/// Une sortie audio du système.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    /// Nom donné par le système (sert aussi d'identifiant au choix de l'utilisateur).
    pub name: String,
    /// C'est la sortie par défaut du système.
    pub is_default: bool,
    /// Fréquence d'échantillonnage de la sortie, en Hz.
    pub sample_rate: u32,
    pub channels: u16,
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_owned())
}

/// Les sorties audio disponibles, la sortie par défaut du système d'abord.
pub fn output_devices() -> Vec<OutputDevice> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|d| device_name(&d));
    let mut out: Vec<OutputDevice> = host
        .output_devices()
        .map(|devices| {
            devices
                .filter_map(|d| {
                    let name = device_name(&d)?;
                    let config = d.default_output_config().ok()?;
                    Some(OutputDevice {
                        is_default: default.as_deref() == Some(name.as_str()),
                        name,
                        sample_rate: config.sample_rate(),
                        channels: config.channels(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    // Un même nom deux fois (pilotes qui doublent une sortie) : une seule ligne.
    let mut seen = std::collections::HashSet::new();
    out.retain(|d| seen.insert(d.name.clone()));
    out.sort_by_key(|d| !d.is_default);
    out
}

impl Player {
    /// Ouvre la sortie audio par défaut et démarre les threads.
    pub fn new() -> Result<Self, Error> {
        Self::open(None)
    }

    /// Ouvre la sortie nommée (celle de `output_devices`), ou la sortie par défaut si
    /// `name` est `None` ou si cette sortie n'existe plus (casque débranché).
    pub fn open(name: Option<&str>) -> Result<Self, Error> {
        let host = cpal::default_host();
        let chosen = name.and_then(|wanted| {
            host.output_devices()
                .ok()?
                .find(|d| device_name(d).is_some_and(|n| n == wanted))
        });
        let device = chosen
            .or_else(|| host.default_output_device())
            .ok_or_else(|| Error::Output("aucune sortie audio".into()))?;
        let config = device.default_output_config().map_err(|e| Error::Output(e.to_string()))?;
        let rate = config.sample_rate();
        let channels = config.channels() as usize;
        let format = config.sample_format();
        let stream_config = config.config();

        let shared = Arc::new(Shared {
            volume: AtomicU32::new(1.0f32.to_bits()),
            paused: AtomicBool::new(true),
            flush: AtomicBool::new(false),
            frames_played: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
            status: Mutex::new(Status {
                state: PlaybackState::Idle,
                position: Duration::ZERO,
                duration: None,
                info: TrackInfo::default(),
            }),
            base_micros: AtomicU64::new(0),
            rate,
            tap: (0..TAP_LEN).map(|_| AtomicU32::new(0)).collect(),
            tap_pos: AtomicUsize::new(0),
        });

        let capacity = (rate as f32 * BUFFER_SECONDS) as usize * channels;
        let (producer, consumer) = RingBuffer::<f32>::new(capacity.max(4096));

        // Thread de sortie : le flux cpal n'est pas `Send` sur toutes les plateformes,
        // il vit donc dans son propre thread jusqu'à l'arrêt.
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), Error>>();
        let (event_tx, event_rx) = mpsc::channel();
        let out_events = event_tx.clone();
        let out_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("mixtape-output".into())
            .spawn(move || {
                let (d, c, s, e) = (&device, &stream_config, &out_shared, out_events);
                let stream = match format {
                    cpal::SampleFormat::F32 => build::<f32>(d, c, consumer, channels, s, e),
                    cpal::SampleFormat::I16 => build::<i16>(d, c, consumer, channels, s, e),
                    cpal::SampleFormat::U16 => build::<u16>(d, c, consumer, channels, s, e),
                    cpal::SampleFormat::I32 => build::<i32>(d, c, consumer, channels, s, e),
                    other => Err(Error::Output(format!(
                        "format de sortie non pris en charge : {other:?}"
                    ))),
                };
                let stream = match stream
                    .and_then(|s| s.play().map(|_| s).map_err(|e| Error::Output(e.to_string())))
                {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                while !out_shared.shutdown.load(Ordering::Relaxed) {
                    thread::park_timeout(Duration::from_millis(200));
                }
                drop(stream);
            })
            .map_err(|e| Error::Output(e.to_string()))?;
        ready_rx
            .recv()
            .map_err(|_| Error::Output("le thread de sortie s'est arrêté".into()))??;

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let dec_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("mixtape-decoder".into())
            .spawn(move || decoder_loop(cmd_rx, event_tx, producer, dec_shared, channels))
            .map_err(|e| Error::Output(e.to_string()))?;

        Ok(Self {
            inner: Arc::new(PlayerInner {
                shared,
                commands: cmd_tx,
                events: Mutex::new(event_rx),
                next_load: AtomicU64::new(1),
            }),
        })
    }

    /// Charge une source et la lit (ou la laisse en pause). Renvoie l'identifiant
    /// de chargement, repris par les événements.
    pub fn load(
        &self,
        spec: SourceSpec,
        paused: bool,
    ) -> u64 {
        let load_id = self.inner.next_load.fetch_add(1, Ordering::Relaxed);
        let _ = self.inner.commands.send(Command::Load { spec, load_id, paused });
        load_id
    }

    pub fn play(&self) {
        let s = &self.inner.shared;
        let mut status = s.status.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(status.state, PlaybackState::Paused | PlaybackState::Playing) {
            status.state = PlaybackState::Playing;
            s.paused.store(false, Ordering::Relaxed);
        }
    }

    pub fn pause(&self) {
        let s = &self.inner.shared;
        let mut status = s.status.lock().unwrap_or_else(|e| e.into_inner());
        if status.state == PlaybackState::Playing {
            status.state = PlaybackState::Paused;
        }
        s.paused.store(true, Ordering::Relaxed);
    }

    pub fn seek(
        &self,
        position: Duration,
    ) {
        let _ = self.inner.commands.send(Command::Seek(position));
    }

    pub fn stop(&self) {
        let _ = self.inner.commands.send(Command::Stop);
    }

    /// Volume linéaire entre 0 et 1, appliqué immédiatement.
    pub fn set_volume(
        &self,
        volume: f32,
    ) {
        let v = if volume.is_nan() { 0.0 } else { volume.clamp(0.0, 1.0) };
        // Courbe perceptive : un curseur à mi-course sonne « à moitié ».
        self.inner.shared.volume.store((v * v).to_bits(), Ordering::Relaxed);
    }

    /// État courant, position calculée à partir des échantillons réellement joués.
    pub fn status(&self) -> Status {
        let s = &self.inner.shared;
        let mut status = s.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let base = Duration::from_micros(s.base_micros.load(Ordering::Relaxed));
        let played = s.frames_played.load(Ordering::Relaxed) as f64 / s.rate as f64;
        status.position = base + Duration::from_secs_f64(played);
        if let Some(d) = status.duration {
            status.position = status.position.min(d);
        }
        status
    }

    /// Événements en attente (fin de piste, erreur).
    pub fn poll_events(&self) -> Vec<PlayerEvent> {
        let rx = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    pub fn sample_rate(&self) -> u32 {
        self.inner.shared.rate
    }

    /// Niveaux de 0 à 1 de `bands` bandes de fréquences (grave → aigu) du son
    /// en cours de lecture. Tout à zéro en pause. Indépendant du volume.
    pub fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        let s = &self.inner.shared;
        if s.paused.load(Ordering::Relaxed) {
            return vec![0.0; bands];
        }
        let end = s.tap_pos.load(Ordering::Relaxed);
        let window = crate::spectrum::WINDOW;
        let samples: Vec<f32> = (0..window)
            .map(|i| {
                let idx = (end + TAP_LEN - window + i) % TAP_LEN;
                f32::from_bits(s.tap[idx].load(Ordering::Relaxed))
            })
            .collect();
        crate::spectrum::analyze(&samples, s.rate, bands)
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: Consumer<f32>,
    channels: usize,
    shared: &Arc<Shared>,
    events: Sender<PlayerEvent>,
) -> Result<cpal::Stream, Error>
where
    T: SizedSample + FromSample<f32>,
{
    let shared = Arc::clone(shared);
    device
        .build_output_stream::<T, _, _>(
            *config,
            move |out: &mut [T], _| {
                if shared.flush.swap(false, Ordering::AcqRel) {
                    let n = consumer.slots();
                    if let Ok(chunk) = consumer.read_chunk(n) {
                        chunk.commit_all();
                    }
                }
                let silence = T::from_sample(0.0f32);
                if shared.paused.load(Ordering::Relaxed) {
                    out.fill(silence);
                    return;
                }
                let volume = f32::from_bits(shared.volume.load(Ordering::Relaxed));
                let available = consumer.slots().min(out.len());
                let available = available - available % channels;
                if let Ok(chunk) = consumer.read_chunk(available) {
                    let (a, b) = chunk.as_slices();
                    let mut tap = shared.tap_pos.load(Ordering::Relaxed);
                    for (i, (dst, src)) in out.iter_mut().zip(a.iter().chain(b.iter())).enumerate()
                    {
                        *dst = T::from_sample(*src * volume);
                        // Un échantillon par image (premier canal) pour le visualiseur.
                        if i % channels == 0 {
                            shared.tap[tap % TAP_LEN].store(src.to_bits(), Ordering::Relaxed);
                            tap = tap.wrapping_add(1);
                        }
                    }
                    shared.tap_pos.store(tap % TAP_LEN, Ordering::Relaxed);
                    chunk.commit_all();
                }
                out[available..].fill(silence);
                shared.frames_played.fetch_add((available / channels) as u64, Ordering::Relaxed);
            },
            move |err| {
                let _ = events.send(PlayerEvent::OutputError(err.to_string()));
            },
            None,
        )
        .map_err(|e| Error::Output(e.to_string()))
}

/// Délai pendant lequel un déplacement refusé est retenté.
const SEEK_RETRY_WINDOW: Duration = Duration::from_secs(20);
/// Intervalle entre deux tentatives.
const SEEK_RETRY_EVERY: Duration = Duration::from_millis(250);

/// Déplacement demandé que la source a refusé (flux encore en téléchargement).
struct DeferredSeek {
    position: Duration,
    deadline: Instant,
    last_try: Instant,
}

impl DeferredSeek {
    fn new(position: Duration) -> Self {
        let now = Instant::now();
        Self { position, deadline: now + SEEK_RETRY_WINDOW, last_try: now }
    }

    fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    /// Vrai si l'intervalle est écoulé (et le compte repart).
    fn due(&mut self) -> bool {
        if self.last_try.elapsed() < SEEK_RETRY_EVERY {
            return false;
        }
        self.last_try = Instant::now();
        true
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "boucle de décodage unique : la scinder sépare des états partagés"
)]
fn decoder_loop(
    commands: Receiver<Command>,
    events: Sender<PlayerEvent>,
    mut producer: Producer<f32>,
    shared: Arc<Shared>,
    channels: usize,
) {
    let mut decoder: Option<Decoder> = None;
    let mut load_id = 0u64;
    let mut eof = false;
    let mut pending: Vec<f32> = Vec::new();
    let capacity = producer.buffer().capacity();

    let reset_output = |shared: &Shared, base: Duration| {
        shared.flush.store(true, Ordering::Release);
        shared.frames_played.store(0, Ordering::Relaxed);
        shared.base_micros.store(base.as_micros() as u64, Ordering::Relaxed);
    };

    // Déplacement refusé : le flux (HLS de SoundCloud…) n'autorise que l'avant
    // tant qu'il n'est pas entièrement reçu. On réessaie quelques secondes plutôt
    // que d'ignorer la demande (sans quoi un retour en arrière ne faisait rien).
    let mut deferred_seek: Option<DeferredSeek> = None;

    // Déplace le décodeur et remet la sortie à zéro. `false` si le flux refuse.
    let apply_seek =
        |d: &mut Decoder, position: Duration, pending: &mut Vec<f32>, eof: &mut bool| {
            let Ok(actual) = d.seek(position) else {
                return false;
            };
            pending.clear();
            *eof = false;
            reset_output(&shared, actual);
            let mut st = shared.status.lock().unwrap_or_else(|e| e.into_inner());
            if st.state == PlaybackState::Ended {
                st.state = PlaybackState::Paused;
            }
            true
        };

    loop {
        if shared.shutdown.load(Ordering::Relaxed) {
            return;
        }
        if let Some(retry) = &mut deferred_seek {
            if retry.expired() {
                deferred_seek = None;
            } else if retry.due()
                && let Some(d) = decoder.as_mut()
                && apply_seek(d, retry.position, &mut pending, &mut eof)
            {
                deferred_seek = None;
            }
        }
        // Sans piste, on attend une commande ; sinon on la regarde sans bloquer.
        let command = if decoder.is_none() || eof {
            match commands.recv_timeout(Duration::from_millis(50)) {
                Ok(c) => Some(c),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        } else {
            commands.try_recv().ok()
        };

        match command {
            Some(Command::Load { spec, load_id: id, paused }) => {
                load_id = id;
                deferred_seek = None;
                shared.paused.store(true, Ordering::Relaxed);
                reset_output(&shared, Duration::ZERO);
                pending.clear();
                eof = false;
                shared.set_state(PlaybackState::Loading);
                match Decoder::open(&spec, shared.rate, channels) {
                    Ok(d) => {
                        {
                            let mut st = shared.status.lock().unwrap_or_else(|e| e.into_inner());
                            st.info = d.info().clone();
                            st.duration = d.info().duration;
                            st.state =
                                if paused { PlaybackState::Paused } else { PlaybackState::Playing };
                        }
                        shared.paused.store(paused, Ordering::Relaxed);
                        decoder = Some(d);
                    }
                    Err(e) => {
                        decoder = None;
                        shared.set_state(PlaybackState::Error(e.to_string()));
                        let _ =
                            events.send(PlayerEvent::Failed { load_id, message: e.to_string() });
                    }
                }
                continue;
            }
            Some(Command::Seek(position)) => {
                deferred_seek = None;
                if let Some(d) = &mut decoder
                    && !apply_seek(d, position, &mut pending, &mut eof)
                {
                    // Source pas encore repositionnable : on continue là où on en
                    // était, et on réessaie un peu plus tard.
                    deferred_seek = Some(DeferredSeek::new(position));
                }
                continue;
            }
            Some(Command::Stop) => {
                deferred_seek = None;
                decoder = None;
                pending.clear();
                shared.paused.store(true, Ordering::Relaxed);
                reset_output(&shared, Duration::ZERO);
                let mut st = shared.status.lock().unwrap_or_else(|e| e.into_inner());
                *st = Status {
                    state: PlaybackState::Idle,
                    position: Duration::ZERO,
                    duration: None,
                    info: TrackInfo::default(),
                };
                continue;
            }
            None => {}
        }

        let Some(d) = &mut decoder else { continue };

        // Fin de piste : on attend que la carte son ait tout joué.
        if eof {
            if pending.is_empty() && producer.slots() == capacity {
                shared.set_state(PlaybackState::Ended);
                shared.paused.store(true, Ordering::Relaxed);
                let _ = events.send(PlayerEvent::Ended { load_id });
                decoder = None;
            }
            continue;
        }

        if pending.is_empty() {
            match d.decode_into(&mut pending) {
                Ok(more) => eof = !more,
                Err(e) => {
                    shared.set_state(PlaybackState::Error(e.to_string()));
                    let _ = events.send(PlayerEvent::Failed { load_id, message: e.to_string() });
                    decoder = None;
                    continue;
                }
            }
        }

        // Copie vers le tampon circulaire autant que la place le permet.
        let n = producer.slots().min(pending.len());
        if n > 0 {
            if let Ok(mut chunk) = producer.write_chunk(n) {
                let (a, b) = chunk.as_mut_slices();
                let split = a.len();
                a.copy_from_slice(&pending[..split]);
                b.copy_from_slice(&pending[split..n]);
                chunk.commit_all();
            }
            pending.drain(..n);
        } else {
            // Tampon plein : la carte son a de l'avance, on patiente un peu.
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::output_devices;

    /// Sans carte son (CI), la liste est simplement vide ; sinon une seule sortie par
    /// défaut, placée en tête, et pas de nom en double.
    #[test]
    fn output_list_is_consistent() {
        let devices = output_devices();
        assert!(devices.iter().filter(|d| d.is_default).count() <= 1);
        if let Some(default) = devices.iter().position(|d| d.is_default) {
            assert_eq!(default, 0);
        }
        let mut names: Vec<_> = devices.iter().map(|d| d.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), devices.len());
    }
}
