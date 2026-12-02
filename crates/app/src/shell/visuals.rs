//! Ce qui suit la piste en cours et les réglages d'apparence : fond (pochette,
//! image, vidéo, dégradé), accent tiré de la pochette, et paroles.
//!
//! Tout le travail lourd (décodage, flou, vidéo, réseau) se fait hors du fil
//! de l'interface ; `sync_visuals` est appelé à chaque tic et compare des clés
//! pour ne relancer que ce qui a changé.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mixtape_theme::{Color, ThemeKind};
use mixtape_ui::backdrop;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use super::AppShell;
use crate::lyrics::{self, Lyrics};
use crate::settings::BackgroundChoice;

/// Taille des images de la vidéo de fond (floue et étirée : inutile d'aller plus haut).
const VIDEO_W: u32 = 480;
const VIDEO_H: u32 = 270;
/// Flou du fond du lecteur plein écran, en pixels d'écran.
const FULL_BLUR: f32 = 90.0;
/// Barres du visualiseur audio de fond, et sa cadence d'affichage (≈ 30 images/s).
const VIZ_BANDS: usize = 32;
const VIZ_FRAME: Duration = Duration::from_millis(33);
/// Cadence d'affichage de la vidéo de fond.
const VIDEO_FRAME: Duration = Duration::from_millis(66);

/// Vidéo de fond décodée par `ffmpeg`, image par image.
struct VideoStream {
    child: Child,
    stop: Arc<AtomicBool>,
}

impl Drop for VideoStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// État du fond et de l'accent.
#[derive(Default)]
pub struct Visuals {
    /// Source du fond affiché (type, fichier, flou, animations).
    key: Option<String>,
    pub current: Option<Arc<RenderImage>>,
    /// Image précédente, sous la nouvelle pendant le fondu.
    pub previous: Option<Arc<RenderImage>>,
    pub generation: u64,
    /// Fondu à chaque changement (non pour la vidéo, qui change sans cesse).
    pub fade: bool,
    /// Images à retirer de l'atlas de GPUI au prochain rendu.
    stale: Vec<Arc<RenderImage>>,
    video: Option<VideoStream>,
    /// Pourquoi le fond choisi ne s'affiche pas.
    pub error: Option<String>,
    accent_key: Option<String>,
    dominant: HashMap<PathBuf, Option<Color>>,
    dominant_pending: HashSet<PathBuf>,
    /// Pochette floutée du lecteur plein écran (indépendante du fond choisi).
    full_key: Option<PathBuf>,
    pub full: Option<Arc<RenderImage>>,
    pub full_previous: Option<Arc<RenderImage>>,
    pub full_generation: u64,
}

impl std::fmt::Debug for Visuals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visuals")
            .field("key", &self.key)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Visuals {
    fn retire(&mut self) {
        self.stale.extend(self.previous.take());
        self.stale.extend(self.current.take());
    }

    /// Montre une nouvelle image ; l'ancienne reste dessous pendant le fondu.
    fn show(&mut self, image: Arc<RenderImage>, fade: bool) {
        self.stale.extend(self.previous.take());
        if fade {
            self.previous = self.current.take();
        } else {
            self.stale.extend(self.current.take());
        }
        self.current = Some(image);
        self.fade = fade;
        self.generation += 1;
    }
}

/// Paroles de la piste en cours.
#[derive(Debug, Clone)]
pub enum LyricState {
    Loading,
    /// Partagées avec le lecteur plein écran, qui se redessine à chaque image.
    Ready(std::sync::Arc<Lyrics>),
    Missing,
    /// Échec (réseau…) et quand : on réessaie après [`LYRICS_RETRY`].
    Failed(String, std::time::Instant),
}

/// Délai avant de redemander des paroles qui n'ont pas pu être chargées.
const LYRICS_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

pub(super) fn lyrics_key(title: &str, artist: &str) -> String {
    format!("{title}\u{1f}{artist}")
}

impl AppShell {
    /// À appeler à chaque tic et après un changement de réglage.
    pub(super) fn sync_visuals(&mut self, cx: &mut Context<Self>) {
        self.ensure_hd_artwork(cx);
        self.sync_backdrop(cx);
        self.sync_full_backdrop(cx);
        self.sync_accent(cx);
        self.sync_lyrics(cx);
    }

    /// Adresse haute définition de la pochette en cours, si le service en a une.
    fn current_hd_url(&self) -> Option<String> {
        let track = self.queue.current()?;
        let remote = self
            .catalog
            .get(&track.id)
            .filter(|r| r.provider == track.provider)?;
        let url =
            self.artwork
                .url_for(remote.provider, &remote.id, remote.artwork_url.as_deref())?;
        crate::artwork::hires_url(&url)
    }

    /// Pochette en cours en haute définition, une fois téléchargée ; sinon la
    /// pochette ordinaire (lecteur plein écran et fond « pochette »).
    pub(super) fn current_artwork_hd(&self) -> Option<PathBuf> {
        self.current_hd_url()
            .and_then(|u| self.artwork.get(&u))
            .or_else(|| self.now_playing().and_then(|n| n.image))
    }

    fn ensure_hd_artwork(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.current_hd_url() {
            self.ensure_artwork(&url, cx);
        }
    }

    /// Le fond choisi est le visualiseur audio.
    pub(super) fn visualizer_active(&self) -> bool {
        self.visuals
            .key
            .as_deref()
            .is_some_and(|k| k.starts_with("visualizer|"))
    }

    fn sync_backdrop(&mut self, cx: &mut Context<Self>) {
        let a = self.settings.appearance.clone();
        let choice = self.background_choice(cx);
        let source = match choice {
            BackgroundChoice::Artwork => self.current_artwork_hd().map(|p| (false, p)),
            BackgroundChoice::Image => a.image_path.clone().map(|p| (false, p)),
            BackgroundChoice::Video => a.video_path.clone().map(|p| (true, p)),
            BackgroundChoice::Visualizer
            | BackgroundChoice::Gradient
            | BackgroundChoice::Plain => None,
        };
        // Le flou est arrondi à 2 px : glisser le curseur ne relance pas tout à chaque pixel.
        let blur = (a.blur / 2.0).round() * 2.0;
        let visualizer = choice == BackgroundChoice::Visualizer;
        let key = if visualizer {
            Some(format!("visualizer|{blur}|{}", a.reduce_motion))
        } else {
            source
                .as_ref()
                .map(|(video, p)| format!("{video}|{}|{blur}|{}", p.display(), a.reduce_motion))
        };
        if key == self.visuals.key {
            return;
        }
        self.visuals.key = key.clone();
        self.visuals.video = None;
        self.visuals.error = None;
        if visualizer {
            self.visuals.retire();
            self.start_visualizer(blur, a.reduce_motion, key, cx);
            cx.notify();
            return;
        }
        match source {
            None => self.visuals.retire(),
            Some((false, path)) => {
                let task = cx
                    .background_executor()
                    .spawn(async move { backdrop::prepare(&path, blur) });
                cx.spawn(async move |this, cx| {
                    let result = task.await;
                    let _ = this.update(cx, |shell, cx| {
                        if shell.visuals.key != key {
                            return;
                        }
                        match result {
                            Ok(prepared) => shell.visuals.show(prepared.image, true),
                            Err(e) => {
                                shell.visuals.retire();
                                shell.visuals.error = Some(t!("bg-file-error", error = e));
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            Some((true, path)) => self.start_video(path, blur, a.reduce_motion, key, cx),
        }
        cx.notify();
    }

    /// Visualiseur audio en fond : le spectre du moteur, lissé, dessiné en
    /// barres puis flouté (hors du rendu : une petite image étirée).
    fn start_visualizer(
        &mut self,
        blur: f32,
        still: bool,
        key: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let mut levels = vec![0.0f32; VIZ_BANDS];
        let mut was_silent = false;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(VIZ_FRAME).await;
                let alive = this.update(cx, |shell, cx| {
                    if shell.visuals.key != key {
                        return false;
                    }
                    let raw = if still {
                        // « Réduire les animations » : un profil fixe, sans mouvement.
                        (0..VIZ_BANDS)
                            .map(|i| 0.25 + 0.2 * (i as f32 * 0.45).sin().abs())
                            .collect()
                    } else {
                        shell
                            .player
                            .as_ref()
                            .map_or_else(|| vec![0.0; VIZ_BANDS], |p| p.spectrum(VIZ_BANDS))
                    };
                    for (level, target) in levels.iter_mut().zip(&raw) {
                        // Montée rapide, descente lente : les barres « retombent ».
                        *level = if *target > *level {
                            *level + (*target - *level) * 0.55
                        } else {
                            *level * 0.9 + *target * 0.1
                        };
                    }
                    let silent = levels.iter().all(|l| *l < 0.01);
                    if silent && was_silent {
                        return true;
                    }
                    was_silent = silent;
                    let theme = cx.theme();
                    let bg = theme.colors.surface.mix(Color::BLACK, 0.45);
                    let image =
                        backdrop::visualizer_frame(&levels, bg, theme.colors.accent, blur);
                    shell.visuals.show(image, false);
                    cx.notify();
                    !still
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_video(
        &mut self,
        path: PathBuf,
        blur: f32,
        still: bool,
        key: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let mut filter = format!(
            "scale={VIDEO_W}:{VIDEO_H}:force_original_aspect_ratio=increase,crop={VIDEO_W}:{VIDEO_H},fps=15"
        );
        let sigma = blur * VIDEO_W as f32 / 1440.0;
        if sigma >= 0.5 {
            filter.push_str(&format!(",gblur=sigma={sigma:.1}"));
        }
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-loglevel", "error", "-nostdin"]);
        if !still {
            // Boucle, au rythme de la vidéo.
            cmd.args(["-stream_loop", "-1", "-re"]);
        }
        cmd.arg("-i").arg(&path);
        cmd.args(["-an", "-vf", &filter]);
        if still {
            cmd.args(["-frames:v", "1"]);
        }
        cmd.args(["-f", "rawvideo", "-pix_fmt", "bgra", "-"]);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(_) => {
                self.visuals.retire();
                self.visuals.error = Some(t!("bg-video-missing"));
                return;
            }
        };
        let Some(mut stdout) = child.stdout.take() else {
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let latest: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
        let ended = Arc::new(AtomicBool::new(false));
        {
            let (stop, latest, ended) = (stop.clone(), latest.clone(), ended.clone());
            std::thread::spawn(move || {
                let mut frame = vec![0u8; (VIDEO_W * VIDEO_H * 4) as usize];
                while !stop.load(Ordering::Relaxed) && stdout.read_exact(&mut frame).is_ok() {
                    if let Ok(mut slot) = latest.lock() {
                        *slot = Some(frame.clone());
                    }
                }
                ended.store(true, Ordering::Relaxed);
            });
        }
        self.visuals.video = Some(VideoStream {
            child,
            stop: stop.clone(),
        });
        let mut shown_any = false;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(VIDEO_FRAME).await;
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let frame = latest.lock().ok().and_then(|mut s| s.take());
                let done = ended.load(Ordering::Relaxed);
                let alive = this.update(cx, |shell, cx| {
                    if shell.visuals.key != key {
                        return false;
                    }
                    if let Some(image) =
                        frame.and_then(|f| backdrop::from_bgra(VIDEO_W, VIDEO_H, f))
                    {
                        shown_any = true;
                        shell.visuals.show(image, false);
                        cx.notify();
                    } else if done && !shown_any {
                        shell.visuals.error = Some(t!("bg-video-unreadable"));
                        cx.notify();
                    }
                    true
                });
                if !matches!(alive, Ok(true)) || done {
                    break;
                }
            }
        })
        .detach();
    }

    /// Fond du lecteur plein écran : la pochette en cours, très floutée.
    fn sync_full_backdrop(&mut self, cx: &mut Context<Self>) {
        let path = if self.full_player.is_some() {
            self.current_artwork_hd()
        } else {
            None
        };
        if path == self.visuals.full_key {
            return;
        }
        self.visuals.full_key = path.clone();
        let Some(path) = path else {
            let v = &mut self.visuals;
            v.stale.extend(v.full_previous.take());
            v.stale.extend(v.full.take());
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { backdrop::prepare(&path, FULL_BLUR) });
        let key = self.visuals.full_key.clone();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                let v = &mut shell.visuals;
                if v.full_key != key {
                    return;
                }
                if let Ok(prepared) = result {
                    v.stale.extend(v.full_previous.take());
                    v.full_previous = v.full.take();
                    v.full = Some(prepared.image);
                    v.full_generation += 1;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn sync_accent(&mut self, cx: &mut Context<Self>) {
        let now = self.now_playing();
        let base = mixtape_ui::theme::base_theme(cx);
        let key = match (&now, self.settings.appearance.accent_from_artwork) {
            (Some(n), true) => Some(format!(
                "{}|{}|{:?}|{}",
                n.title, n.artist, n.image, base.id
            )),
            _ => None,
        };
        if key == self.visuals.accent_key {
            return;
        }
        let Some(n) = now.filter(|_| key.is_some()) else {
            self.visuals.accent_key = None;
            mixtape_ui::theme::set_accent_override(None, cx);
            return;
        };
        // Couleur de la pochette si elle est analysée, sinon celle du monogramme.
        let color = match &n.image {
            Some(path) => match self.visuals.dominant.get(path) {
                Some(c) => c.unwrap_or(n.color),
                None => {
                    if self.visuals.dominant_pending.insert(path.clone()) {
                        let p = path.clone();
                        let task = cx
                            .background_executor()
                            .spawn(async move { backdrop::dominant_of(&p) });
                        let path = path.clone();
                        cx.spawn(async move |this, cx| {
                            let color = task.await;
                            let _ = this.update(cx, |shell, cx| {
                                shell.visuals.dominant_pending.remove(&path);
                                shell.visuals.dominant.insert(path, color);
                                // Recalcule avec la vraie couleur.
                                shell.visuals.accent_key = None;
                                shell.sync_accent(cx);
                            });
                        })
                        .detach();
                    }
                    n.color
                }
            },
            None => n.color,
        };
        self.visuals.accent_key = key;
        let dark = base.kind == ThemeKind::Dark;
        let accent = backdrop::accent_from(color, base.colors.surface, dark);
        mixtape_ui::theme::set_accent_override(Some(accent), cx);
    }

    /// Ce qu'on sait de la piste en cours pour lui trouver des paroles : titre,
    /// album, durée, et ses identifiants (YouTube, ISRC) quand on les a. Une piste
    /// jouée par repli compte avec l'identifiant de son équivalent YouTube Music.
    fn lyrics_query(&self, n: &super::playback::NowPlaying) -> lyrics::Query {
        let track = self.queue.current();
        let video_id = track.and_then(|t| {
            if t.provider == mixtape_core::ProviderId::YtMusic {
                Some(t.id.clone())
            } else {
                self.matches.get(&t.to_string()).map(|m| m.id.clone())
            }
        });
        let isrc = track.and_then(|t| {
            t.isrc.clone().or_else(|| {
                self.catalog
                    .get(&t.id)
                    .filter(|r| r.provider == t.provider)
                    .and_then(|r| r.isrc.clone())
            })
        });
        lyrics::Query {
            title: n.title.clone(),
            artist: n.artist.clone(),
            album: n.album.clone(),
            duration_ms: n.duration_ms,
            video_id,
            isrc,
        }
    }

    fn sync_lyrics(&mut self, cx: &mut Context<Self>) {
        if self.full_player.is_none() {
            return;
        }
        let Some(n) = self.now_playing() else {
            return;
        };
        let key = lyrics_key(&n.title, &n.artist);
        match self.lyrics.get(&key) {
            Some(LyricState::Failed(_, at)) if at.elapsed() >= LYRICS_RETRY => {}
            Some(_) => return,
            None => {}
        }
        self.lyrics.insert(key.clone(), LyricState::Loading);
        let query = self.lyrics_query(&n);
        let offline = self.settings.network.offline;
        let task = cx
            .background_executor()
            .spawn(async move { lyrics::fetch(&query, offline) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                let state = match result {
                    Ok(Some(l)) => LyricState::Ready(std::sync::Arc::new(l)),
                    Ok(None) => LyricState::Missing,
                    Err(e) => LyricState::Failed(e, std::time::Instant::now()),
                };
                shell.lyrics.insert(key, state);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Fond d'image (pochette, image ou vidéo), voilé. `None` : pas d'image
    /// prête, la structure dessine le halo ambiant à la place.
    pub(super) fn backdrop_layer(&mut self, window: &mut Window, cx: &App) -> Option<AnyElement> {
        // Les images remplacées ne sont plus dessinées : on libère l'atlas.
        for image in self.visuals.stale.drain(..) {
            let _ = window.drop_image(image);
        }
        let current = self.visuals.current.clone()?;
        let theme = cx.theme();
        let a = &self.settings.appearance;
        let veil = (0.2 + a.dim * 0.75).min(0.95);
        let veil_color = match theme.kind {
            ThemeKind::Dark => hsla(0.0, 0.0, 0.0, veil),
            ThemeKind::Light => theme.colors.surface.alpha(veil),
        };
        let fill = |image: Arc<RenderImage>| {
            img(image)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .object_fit(ObjectFit::Cover)
        };
        let top: AnyElement = if self.visuals.fade {
            let ms = if a.reduce_motion { 120 } else { 600 };
            fill(current)
                .with_animation(
                    ("backdrop-fade", self.visuals.generation as usize),
                    Animation::new(Duration::from_millis(ms)),
                    |el, t| el.opacity(t),
                )
                .into_any_element()
        } else {
            fill(current).into_any_element()
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .overflow_hidden()
                .children(self.visuals.previous.clone().map(fill))
                .child(top)
                .child(div().absolute().top_0().left_0().size_full().bg(veil_color))
                .into_any_element(),
        )
    }
}
