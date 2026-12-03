//! Moteur de lecture du navigateur : même API que celui du bureau, sans fil ni
//! tampon circulaire.
//!
//! Le navigateur n'a qu'un fil, et Web Audio joue sur le sien. Une minuterie
//! (`setInterval`) décode un peu d'avance, et chaque bloc décodé devient un
//! `AudioBufferSourceNode` programmé à la suite du précédent : la lecture reste
//! continue même si le fil principal bute un instant. Pause et reprise passent
//! par `AudioContext.suspend()`/`resume()`, qui figent aussi `currentTime`, donc
//! la position.
//!
//! Limites : un `Player` ne se partage pas entre fils (il n'est ni `Send` ni
//! `Sync`), le contexte audio ne démarre qu'après un geste de l'utilisateur
//! (appeler `load` ou `play` depuis un clic), et seules les sources `Media`
//! s'ouvrent (voir `SourceSpec::open`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AnalyserNode, AudioBufferSourceNode, AudioContext, GainNode};

use crate::status::{PlaybackState, PlayerEvent, Status};
use crate::{Decoder, Error, SourceSpec, TrackInfo};

/// Le moteur ne produit que du stéréo, comme celui du bureau.
const CHANNELS: usize = 2;
/// Son décodé d'avance (secondes de contexte audio).
const LOOKAHEAD: f64 = 0.6;
/// Intervalle de la minuterie de décodage.
const TICK_MS: i32 = 40;
/// Blocs décodés au plus par passage, pour ne pas figer l'interface.
const MAX_BLOCKS_PER_TICK: usize = 8;
/// Taille de l'analyseur : au moins `spectrum::WINDOW`, puissance de deux.
const ANALYSER_SIZE: u32 = 2048;
/// Délai entre « maintenant » et le début d'une piste qu'on vient de charger.
const START_DELAY: f64 = 0.03;

fn out_err(e: JsValue) -> Error {
    Error::Output(e.as_string().unwrap_or_else(|| format!("{e:?}")))
}

struct Inner {
    ctx: AudioContext,
    gain: GainNode,
    analyser: AnalyserNode,
    rate: u32,

    status: Status,
    decoder: Option<Decoder>,
    load_id: u64,
    next_load: u64,
    paused: bool,
    eof: bool,
    /// Échantillons décodés pas encore programmés (entrelacés, stéréo).
    pending: Vec<f32>,

    /// Instant du contexte où le prochain bloc commencera.
    next_start: f64,
    /// Position dans la piste (secondes) à l'instant `origin` du contexte.
    base: f64,
    origin: f64,
    /// Blocs programmés et instant où chacun finit.
    sources: Vec<(AudioBufferSourceNode, f64)>,

    events: Vec<PlayerEvent>,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
}

struct Handle {
    cell: RefCell<Inner>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        let inner = self.cell.get_mut();
        if let (Some((id, _)), Some(window)) = (inner.timer.take(), web_sys::window()) {
            window.clear_interval_with_handle(id);
        }
        inner.stop_sources();
        let _ = inner.ctx.close();
    }
}

/// Lecteur audio du navigateur. Bon marché à cloner ; le dernier clone détruit
/// arrête la minuterie et ferme le contexte audio.
#[derive(Clone)]
pub struct Player {
    inner: Rc<Handle>,
}

impl std::fmt::Debug for Player {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Player").field("backend", &"web-audio").finish_non_exhaustive()
    }
}

impl Inner {
    fn now(&self) -> f64 {
        self.ctx.current_time()
    }

    fn fail(
        &mut self,
        message: String,
    ) {
        self.status.state = PlaybackState::Error(message.clone());
        self.events.push(PlayerEvent::Failed { load_id: self.load_id, message });
        self.decoder = None;
        self.pending.clear();
    }

    /// Arrête les blocs programmés (déplacement, arrêt, fermeture).
    fn stop_sources(&mut self) {
        for (source, _) in self.sources.drain(..) {
            // La version propre à `AudioBufferSourceNode` est dépréciée : on passe par
            // le type parent, qui porte la méthode.
            let scheduled: &web_sys::AudioScheduledSourceNode = &source;
            let _ = scheduled.stop();
            let _ = source.disconnect();
        }
    }

    /// Repart de zéro pour jouer à partir de la position `base`.
    fn restart_timeline(
        &mut self,
        base: f64,
    ) {
        self.stop_sources();
        self.pending.clear();
        self.eof = false;
        self.base = base;
        self.next_start = self.now() + START_DELAY;
        self.origin = self.next_start;
    }

    fn position(&self) -> f64 {
        self.base + (self.now() - self.origin).max(0.0)
    }

    /// Transforme les échantillons décodés en un bloc programmé à la suite.
    fn schedule_pending(&mut self) -> Result<(), JsValue> {
        let frames = self.pending.len() / CHANNELS;
        if frames == 0 {
            self.pending.clear();
            return Ok(());
        }
        let now = self.now();
        // Panne d'alimentation : le son a manqué. On ne compte pas le trou dans la
        // position, sans quoi elle avancerait plus vite que ce qu'on entend.
        if self.next_start < now {
            self.origin += now - self.next_start;
            self.next_start = now;
        }

        let buffer = self.ctx.create_buffer(CHANNELS as u32, frames as u32, self.rate as f32)?;
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        for frame in self.pending.chunks_exact(CHANNELS) {
            left.push(frame[0]);
            right.push(frame[1]);
        }
        buffer.copy_to_channel(&mut left, 0)?;
        buffer.copy_to_channel(&mut right, 1)?;

        let source = self.ctx.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        source.connect_with_audio_node(&self.analyser)?;
        source.start_with_when(self.next_start)?;
        self.next_start += frames as f64 / f64::from(self.rate);
        self.sources.push((source, self.next_start));
        self.pending.clear();
        Ok(())
    }

    /// Un passage de la minuterie : décode jusqu'à avoir `LOOKAHEAD` d'avance, et
    /// signale la fin de piste quand tout a été joué.
    fn tick(&mut self) {
        let now = self.now();
        self.sources.retain(|(_, end)| *end > now);
        if self.decoder.is_none() {
            return;
        }

        if self.eof {
            if self.pending.is_empty() && now >= self.next_start {
                self.status.state = PlaybackState::Ended;
                self.paused = true;
                self.events.push(PlayerEvent::Ended { load_id: self.load_id });
                self.decoder = None;
                let _ = self.ctx.suspend();
            }
            return;
        }

        for _ in 0..MAX_BLOCKS_PER_TICK {
            if self.next_start - self.now() >= LOOKAHEAD {
                break;
            }
            if self.pending.is_empty() {
                let decoded = match self.decoder.as_mut() {
                    Some(d) => d.decode_into(&mut self.pending),
                    None => return,
                };
                match decoded {
                    Ok(more) => self.eof = !more,
                    Err(e) => return self.fail(e.to_string()),
                }
            }
            if let Err(e) = self.schedule_pending() {
                return self.fail(out_err(e).to_string());
            }
            if self.eof {
                break;
            }
        }
    }
}

/// Une sortie audio du système. Le navigateur n'en expose pas : la liste est vide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    pub name: String,
    pub is_default: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Le navigateur choisit lui-même la sortie : rien à énumérer.
pub fn output_devices() -> Vec<OutputDevice> {
    Vec::new()
}

impl Player {
    /// Comme [`Player::new`] : le navigateur n'a qu'une sortie, le nom est ignoré.
    pub fn open(_name: Option<&str>) -> Result<Self, Error> {
        Self::new()
    }

    /// Crée le contexte audio du navigateur et lance la minuterie de décodage.
    ///
    /// Le contexte démarre « suspendu » tant que l'utilisateur n'a pas interagi
    /// avec la page : `load` et `play` le réveillent, depuis un clic.
    pub fn new() -> Result<Self, Error> {
        let ctx = AudioContext::new().map_err(out_err)?;
        let gain = ctx.create_gain().map_err(out_err)?;
        let analyser = ctx.create_analyser().map_err(out_err)?;
        analyser.set_fft_size(ANALYSER_SIZE);
        analyser.set_smoothing_time_constant(0.0);
        // source → analyseur (avant le volume) → gain → sortie.
        analyser.connect_with_audio_node(&gain).map_err(out_err)?;
        gain.connect_with_audio_node(&ctx.destination()).map_err(out_err)?;
        let rate = ctx.sample_rate().round() as u32;

        let inner = Rc::new(Handle {
            cell: RefCell::new(Inner {
                ctx,
                gain,
                analyser,
                rate,
                status: Status {
                    state: PlaybackState::Idle,
                    position: Duration::ZERO,
                    duration: None,
                    info: TrackInfo::default(),
                },
                decoder: None,
                load_id: 0,
                next_load: 1,
                paused: true,
                eof: false,
                pending: Vec::new(),
                next_start: 0.0,
                base: 0.0,
                origin: 0.0,
                sources: Vec::new(),
                events: Vec::new(),
                timer: None,
            }),
        });

        // La minuterie ne garde qu'une référence faible : détruire le dernier
        // `Player` la libère.
        let weak = Rc::downgrade(&inner);
        let closure = Closure::<dyn FnMut()>::new(move || {
            if let Some(handle) = weak.upgrade()
                && let Ok(mut inner) = handle.cell.try_borrow_mut()
            {
                inner.tick();
            }
        });
        let window = web_sys::window().ok_or_else(|| Error::Output("pas de fenêtre".into()))?;
        let id = window
            .set_interval_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                TICK_MS,
            )
            .map_err(out_err)?;
        inner.cell.borrow_mut().timer = Some((id, closure));
        Ok(Self { inner })
    }

    fn with<R>(
        &self,
        f: impl FnOnce(&mut Inner) -> R,
    ) -> R {
        f(&mut self.inner.cell.borrow_mut())
    }

    /// Charge une source et la lit (ou la laisse en pause). Renvoie l'identifiant
    /// de chargement, repris par les événements.
    pub fn load(
        &self,
        spec: SourceSpec,
        paused: bool,
    ) -> u64 {
        self.with(|s| {
            let load_id = s.next_load;
            s.next_load += 1;
            s.load_id = load_id;
            s.status.state = PlaybackState::Loading;
            s.restart_timeline(0.0);
            match Decoder::open(&spec, s.rate, CHANNELS) {
                Ok(d) => {
                    s.status.info = d.info().clone();
                    s.status.duration = d.info().duration;
                    s.status.state =
                        if paused { PlaybackState::Paused } else { PlaybackState::Playing };
                    s.paused = paused;
                    s.decoder = Some(d);
                    // Pause : le temps du contexte reste figé, le son d'avance se
                    // prépare quand même et la reprise est immédiate.
                    let _ = if paused { s.ctx.suspend() } else { s.ctx.resume() };
                    s.tick();
                }
                Err(e) => s.fail(e.to_string()),
            }
            load_id
        })
    }

    pub fn play(&self) {
        self.with(|s| {
            if matches!(s.status.state, PlaybackState::Paused | PlaybackState::Playing) {
                s.status.state = PlaybackState::Playing;
                s.paused = false;
                let _ = s.ctx.resume();
            }
        });
    }

    pub fn pause(&self) {
        self.with(|s| {
            if s.status.state == PlaybackState::Playing {
                s.status.state = PlaybackState::Paused;
            }
            s.paused = true;
            let _ = s.ctx.suspend();
        });
    }

    pub fn seek(
        &self,
        position: Duration,
    ) {
        self.with(|s| {
            let Some(d) = s.decoder.as_mut() else { return };
            let Ok(actual) = d.seek(position) else { return };
            s.restart_timeline(actual.as_secs_f64());
            if s.status.state == PlaybackState::Ended {
                s.status.state = PlaybackState::Paused;
            }
            s.tick();
        });
    }

    pub fn stop(&self) {
        self.with(|s| {
            s.decoder = None;
            s.paused = true;
            s.restart_timeline(0.0);
            s.status = Status {
                state: PlaybackState::Idle,
                position: Duration::ZERO,
                duration: None,
                info: TrackInfo::default(),
            };
            let _ = s.ctx.suspend();
        });
    }

    /// Volume linéaire entre 0 et 1, appliqué immédiatement.
    pub fn set_volume(
        &self,
        volume: f32,
    ) {
        let v = if volume.is_nan() { 0.0 } else { volume.clamp(0.0, 1.0) };
        // Même courbe perceptive que sur le bureau.
        self.with(|s| s.gain.gain().set_value(v * v));
    }

    /// État courant ; la position vient du temps du contexte audio, donc de ce
    /// qui a réellement été joué.
    pub fn status(&self) -> Status {
        self.with(|s| {
            let mut status = s.status.clone();
            status.position = Duration::from_secs_f64(s.position().max(0.0));
            if let Some(d) = status.duration {
                status.position = status.position.min(d);
            }
            status
        })
    }

    /// Événements en attente (fin de piste, erreur).
    pub fn poll_events(&self) -> Vec<PlayerEvent> {
        self.with(|s| std::mem::take(&mut s.events))
    }

    pub fn sample_rate(&self) -> u32 {
        self.with(|s| s.rate)
    }

    /// Niveaux de 0 à 1 de `bands` bandes de fréquences (grave → aigu) du son
    /// en cours de lecture. Tout à zéro en pause. Indépendant du volume.
    pub fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        self.with(|s| {
            if s.paused || s.decoder.is_none() {
                return vec![0.0; bands];
            }
            let mut samples = vec![0.0f32; ANALYSER_SIZE as usize];
            s.analyser.get_float_time_domain_data(&mut samples);
            // La plus récente en dernier, comme le tampon du bureau.
            let window = crate::spectrum::WINDOW;
            crate::spectrum::analyze(&samples[samples.len() - window..], s.rate, bands)
        })
    }
}
