//! État de l'installeur et boucle d'événements : navigation entre les écrans,
//! lancement du moteur dans un fil, réception de son avancement.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{AppContext, ClipboardItem, Context, Entity, FocusHandle, PathPromptOptions, Window};
use gpui_kit::base::input::{InputEvent, InputState};
use mixtape_core::layout;
use mixtape_core::version::{Channel, Version};

use mixtape_motion::approach;
use mixtape_installer::engine::{
    Cancel, Event, Failure, FailureKind, INSTALL_TASK_COUNT, InstallJob, Integration, Layout,
    NoIntegration, Options, Outcome, SystemIntegration, TaskState, UNINSTALL_TASK_COUNT,
    UninstallJob, find_layout, install, installed_size, uninstall,
};
use mixtape_installer::flow::{Args, Direction, Display, Kind, Mode, Step};
use mixtape_installer::i18n::Texts;
use mixtape_installer::paths::{self, DirIssue, Remaining};
use mixtape_installer::payload::{self, Payload};

/// Durée pendant laquelle l'écran qui part reste affiché (plus long que sa sortie).
const LEAVE_MS: u64 = 260;
/// Pause entre la fin du moteur et l'écran de réussite : on voit la barre atteindre 100 %.
const FINISH_BEAT_MS: u64 = 650;

/// Avancement d'une installation ou d'une désinstallation en cours.
#[derive(Debug)]
pub struct Run {
    pub tasks: Vec<TaskState>,
    /// Avancement annoncé par le moteur.
    pub target: f32,
    /// Avancement affiché : rattrape `target` en douceur.
    pub shown: f32,
    pub last_frame: Instant,
    pub started: Instant,
    pub logs: Vec<String>,
    pub details: bool,
    pub cancel: Option<Arc<Cancel>>,
    /// Le moteur tourne (de son lancement à son dernier événement).
    pub active: bool,
    /// Annulation demandée, le moteur n'a pas encore répondu.
    pub cancelling: bool,
}

impl Run {
    fn new(task_count: usize) -> Self {
        Self {
            tasks: vec![TaskState::Todo; task_count],
            target: 0.0,
            shown: 0.0,
            last_frame: Instant::now(),
            started: Instant::now(),
            logs: Vec::new(),
            details: false,
            cancel: None,
            active: false,
            cancelling: false,
        }
    }

    /// Fait avancer l'affichage d'une image. Renvoie vrai tant qu'il reste du chemin.
    pub fn advance_display(
        &mut self,
        now: Instant,
    ) -> bool {
        // Plafonné : après une longue pause sans image, la barre ne saute pas d'un coup.
        let dt = now.saturating_duration_since(self.last_frame).as_secs_f32().min(1.0 / 30.0);
        self.last_frame = now;
        self.shown = approach(self.shown, self.target, dt, 9.0);
        if (self.target - self.shown).abs() < 0.0008 {
            self.shown = self.target;
            return false;
        }
        true
    }

    /// Temps restant estimé, une fois l'avancement assez grand pour être fiable.
    pub fn remaining(&self) -> Option<Remaining> {
        let p = self.shown;
        if !(0.08..1.0).contains(&p) {
            return None;
        }
        let elapsed = self.started.elapsed().as_secs_f32();
        Some(Remaining::from_seconds(elapsed * (1.0 - p) / p))
    }
}

/// Une langue proposée par le sélecteur.
pub type LanguageChoice = (&'static str, String);

pub struct Installer {
    pub args: Args,
    pub mode: Mode,
    pub texts: Texts,
    pub languages: Vec<LanguageChoice>,
    pub lang_open: bool,
    pub lang_toggles: u64,
    pub focus: FocusHandle,

    pub step: Step,
    pub leaving: Option<Step>,
    pub direction: Direction,
    /// Change à chaque transition : clé des animations d'entrée.
    pub nav: u64,
    pub rail_from: usize,

    /// Version portée par cet installeur, ou installée (désinstallation).
    pub version: String,
    pub signed: bool,
    /// Aucune charge utile : rien n'est écrit.
    pub kind: Kind,
    pub installed: Option<Layout>,
    pub payload_size: u64,
    /// Rien n'est écrit ni lancé (version de développement sans charge utile).
    pub simulated: bool,

    pub accepted: bool,
    pub options: Options,
    pub dir_input: Entity<InputState>,
    pub dir_issue: Option<DirIssue>,
    /// `(libre, lecteur)` du volume du dossier choisi.
    pub space: Option<(u64, String)>,

    pub run: Run,
    pub failure: Option<Failure>,
    pub copied: bool,
    pub launch_after: bool,
    pub keep_data: bool,
    /// Halo de la barre latérale.
    pub glow: Option<Arc<gpui::RenderImage>>,
    pub closing: bool,
    system: Arc<dyn Integration>,
}

impl std::fmt::Debug for Installer {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Installer")
            .field("step", &self.step)
            .field("mode", &self.mode)
            .finish()
    }
}

/// Ce que l'installeur sait de la machine au démarrage.
struct Facts {
    system: Arc<dyn Integration>,
    installed: Option<Layout>,
    version: String,
    signed: bool,
    payload_size: u64,
    simulated: bool,
}

impl Facts {
    fn gather(mode: Mode) -> Self {
        let payload = Payload::from_current_exe().ok().flatten();
        let signed = payload::embedded_public_key().is_some()
            && payload.as_ref().is_some_and(Payload::is_signed);
        let payload_size = installed_size(payload.as_ref());
        match mode {
            Mode::Install => {
                let demo = payload.is_none();
                let system: Arc<dyn Integration> =
                    if demo { Arc::new(NoIntegration) } else { Arc::new(SystemIntegration) };
                let mut installed = system.installed_location().and_then(|dir| Layout::read(&dir));
                // Pour voir les écrans de mise à jour sans rien installer.
                if let (true, Ok(fake)) = (demo, std::env::var("MIXTAPE_DEV_INSTALLED")) {
                    installed = Some(Layout {
                        dir: paths::default_install_dir(None),
                        version: fake,
                        files: Vec::new(),
                        services: Default::default(),
                    });
                }
                Self {
                    system,
                    installed,
                    version: mixtape_installer::VERSION.to_owned(),

                    signed,
                    payload_size,
                    simulated: demo,
                }
            }
            Mode::Uninstall => {
                let running = std::env::current_exe().ok();
                let real: Arc<dyn Integration> = Arc::new(SystemIntegration);
                let installed = find_layout(&*real, running.as_deref());
                // Sans installation à retirer : on montre l'écran, sans rien toucher.
                let demo = installed.is_none();
                let system: Arc<dyn Integration> =
                    if demo { Arc::new(NoIntegration) } else { real };
                let version = installed
                    .as_ref()
                    .map_or_else(|| mixtape_installer::VERSION.to_owned(), |l| l.version.clone());
                Self {
                    system,
                    installed,
                    version,
                    signed,
                    payload_size,
                    simulated: demo,
                }
            }
        }
    }
}

impl Installer {
    pub fn new(
        args: Args,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let texts = match &args.lang {
            Some(id) => Texts::for_id(id),
            None => Texts::system(),
        };
        let mode = args.mode;
        let facts = Facts::gather(mode);
        let kind =
            Kind::classify(facts.installed.as_ref().map(|l| l.version.as_str()), &facts.version);
        let kind = if mode == Mode::Install { kind } else { Kind::Fresh };

        let options = mixtape_installer::headless::options_for(facts.installed.as_ref(), &args);
        let dir_text = options.dir.display().to_string();
        let dir_input = cx.new(|cx| InputState::new(window, cx).default_value(dir_text));
        cx.subscribe_in(&dir_input, window, |this, input, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                let text = input.read(cx).value().to_string();
                this.set_dir_text(&text, cx);
            }
        })
        .detach();

        // Fermer la fenêtre pendant un travail l'annule (installation) ou est refusé
        // (désinstallation : on ne l'interrompt pas à moitié).
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |this, cx| this.request_close(cx)).unwrap_or(true)
        });

        let start_step = args.step.unwrap_or(match args.display {
            Display::Passive => Step::Progress,
            _ => Step::Welcome,
        });
        let task_count =
            if mode == Mode::Install { INSTALL_TASK_COUNT } else { UNINSTALL_TASK_COUNT };
        let mut this = Self {
            mode,
            languages: mixtape_installer::i18n::language_names(),
            lang_open: false,
            lang_toggles: 0,
            focus: cx.focus_handle(),
            step: start_step,
            leaving: None,
            direction: Direction::Forward,
            nav: 0,
            rail_from: start_step.rail_index(mode),
            version: facts.version,
            signed: facts.signed,
            kind,
            installed: facts.installed,
            payload_size: facts.payload_size,
            simulated: facts.simulated,
            accepted: true,
            options,
            dir_input,
            dir_issue: None,
            space: None,
            run: Run::new(task_count),
            failure: None,
            copied: false,
            launch_after: args.launch || mode == Mode::Install,
            keep_data: !args.purge,
            glow: super::glow::image(),
            closing: false,
            system: facts.system,
            texts,
            args,
        };
        this.refresh_space();
        window.set_window_title(&this.window_title());
        this.seed_preview(start_step);
        if this.args.display == Display::Passive && this.args.step.is_none() {
            this.start_run(cx);
        }
        this
    }

    /// Données factices pour ouvrir directement un écran (`--step`).
    fn seed_preview(
        &mut self,
        step: Step,
    ) {
        if self.args.step.is_none() {
            return;
        }
        match step {
            Step::Progress => {
                let n = self.run.tasks.len();
                self.run.tasks[0] = TaskState::Done;
                if n > 1 {
                    self.run.tasks[1] = TaskState::Active;
                }
                self.run.target = 0.64;
                self.run.shown = 0.64;
                self.run.started = Instant::now() - Duration::from_secs(10);
                self.run.logs = vec![
                    "signature ed25519 ok".into(),
                    "extraction mixtape.exe (38.1 MB)".into(),
                    "copie locales/fr-FR/main.ftl".into(),
                ];
            }
            Step::Error => {
                self.failure = Some(Failure::new(
                    FailureKind::AccessDenied,
                    r"C:\Program Files\mixtape",
                    "Access is denied. (os error 5)",
                ));
            }
            _ => {}
        }
    }

    pub fn window_title(&self) -> String {
        self.texts.t(match self.mode {
            Mode::Install => "window-title-install",
            Mode::Uninstall => "window-title-uninstall",
        })
    }

    pub fn channel(&self) -> Channel {
        Version::parse(&self.version).map_or(Channel::Stable, |v| v.channel())
    }

    // ----- navigation -------------------------------------------------------

    pub fn go(
        &mut self,
        to: Step,
        cx: &mut Context<Self>,
    ) {
        if to == self.step {
            return;
        }
        self.direction = Direction::between(self.step, to);
        self.rail_from = self.step.rail_index(self.mode);
        self.leaving = Some(self.step);
        self.step = to;
        self.nav += 1;
        self.lang_open = false;
        let nav = self.nav;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(LEAVE_MS)).await;
            this.update(cx, |this, cx| {
                if this.nav == nav {
                    this.leaving = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn set_language(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.texts = Texts::for_id(id);
        self.lang_open = false;
        window.set_window_title(&self.window_title());
        cx.notify();
    }

    pub fn toggle_language_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.lang_open = !self.lang_open;
        self.lang_toggles += 1;
        cx.notify();
    }

    /// Entrée : l'action principale de l'écran.
    pub fn on_enter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (self.mode, self.step) {
            (_, Step::Welcome) if self.mode == Mode::Install => {
                if self.accepted {
                    self.start_run(cx);
                    self.go(Step::Progress, cx);
                }
            }
            (_, Step::Welcome) => self.start_run(cx),
            (_, Step::Options) => {
                if self.dir_issue.is_none() {
                    self.start_run(cx);
                    self.go(Step::Progress, cx);
                }
            }
            (_, Step::Done) => self.finish(window, cx),
            (_, Step::Error) => self.retry(cx),
            (_, Step::Progress) => {}
        }
    }

    /// Échap : revenir, ou annuler.
    pub fn on_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.lang_open {
            self.lang_open = false;
            cx.notify();
            return;
        }
        match self.step {
            Step::Welcome if self.mode == Mode::Uninstall => window.remove_window(),
            Step::Welcome => window.remove_window(),
            Step::Options => self.go(Step::Welcome, cx),
            Step::Progress => self.cancel(cx),
            Step::Done | Step::Error => {}
        }
    }

    // ----- dossier ----------------------------------------------------------

    pub fn set_dir_text(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        match paths::validate_dir(text) {
            Ok(dir) => {
                self.options.dir = dir;
                self.dir_issue = None;
            }
            Err(issue) => self.dir_issue = Some(issue),
        }
        self.refresh_space();
        cx.notify();
    }

    fn refresh_space(&mut self) {
        self.space = paths::free_space(&self.options.dir)
            .map(|free| (free, paths::volume_label(&self.options.dir)));
    }

    pub fn browse(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut chosen))) = picked.await else { return };
            let Some(chosen) = chosen.pop() else { return };
            this.update_in(cx, |this, window, cx| this.choose_dir(chosen, window, cx)).ok();
        })
        .detach();
    }

    /// Un dossier choisi dans l'explorateur : on y ajoute `mixtape`, pour ne pas
    /// mélanger l'application avec le contenu d'un dossier existant.
    fn choose_dir(
        &mut self,
        chosen: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = dir_inside(chosen);
        let text = target.display().to_string();
        // Le champ prévient `set_dir_text` par son événement de changement.
        self.dir_input.update(cx, |input, cx| input.set_value(text, window, cx));
    }

    // ----- travail ----------------------------------------------------------

    /// Lance le moteur du mode courant et passe à l'écran de progression.
    pub fn start_run(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let count = match self.mode {
            Mode::Install => INSTALL_TASK_COUNT,
            Mode::Uninstall => UNINSTALL_TASK_COUNT,
        };
        self.run = Run::new(count);
        self.run.active = true;
        self.failure = None;
        self.copied = false;
        let (tx, mut rx) = mpsc::unbounded::<Event>();
        let emit = move |event: Event| {
            let _ = tx.unbounded_send(event);
        };

        match self.mode {
            Mode::Install => {
                let payload = match Payload::from_current_exe() {
                    Ok(payload) => payload,
                    Err(e) => {
                        let exe = std::env::current_exe().unwrap_or_default();
                        self.fail(Failure::new(FailureKind::Payload, exe, e.to_string()), cx);
                        return;
                    }
                };
                let cancel = Arc::new(Cancel::default());
                let job = InstallJob {
                    payload,
                    options: self.options.clone(),
                    system: self.system.clone(),
                    key: payload::embedded_public_key(),
                    cancel: cancel.clone(),
                    version: self.version.clone(),
                };
                self.run.cancel = Some(cancel);
                std::thread::spawn(move || install(&job, &emit));
            }
            Mode::Uninstall => match self.installed.clone() {
                Some(layout) => {
                    let job = UninstallJob {
                        layout,
                        keep_data: self.keep_data,
                        system: self.system.clone(),
                        user_data: layout::user_data_entries(),
                        running_exe: std::env::current_exe().ok(),
                    };
                    std::thread::spawn(move || uninstall(&job, &emit));
                }
                None => {
                    // Aucune installation : on joue la désinstallation sans rien toucher.
                    let executor = cx.background_executor().clone();
                    cx.background_executor()
                        .spawn(async move {
                            for task in 0..UNINSTALL_TASK_COUNT {
                                emit(Event::Task(task, TaskState::Active));
                                executor.timer(Duration::from_millis(550)).await;
                                emit(Event::Task(task, TaskState::Done));
                                emit(Event::Progress(
                                    (task + 1) as f32 / UNINSTALL_TASK_COUNT as f32,
                                ));
                            }
                            emit(Event::Finished(Outcome::Done));
                        })
                        .detach();
                }
            },
        }

        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.next().await {
                if this.update(cx, |this, cx| this.handle(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        self.go(Step::Progress, cx);
        cx.notify();
    }

    fn handle(
        &mut self,
        event: Event,
        cx: &mut Context<Self>,
    ) {
        match event {
            Event::Task(index, state) => {
                if let Some(task) = self.run.tasks.get_mut(index) {
                    *task = state;
                }
            }
            Event::Progress(p) => self.run.target = p.clamp(0.0, 1.0),
            Event::Log(line) => {
                self.run.logs.push(line);
                let extra = self.run.logs.len().saturating_sub(200);
                self.run.logs.drain(..extra);
            }
            Event::Finished(outcome) => {
                self.finished(outcome, cx);
                return;
            }
        }
        cx.notify();
    }

    fn finished(
        &mut self,
        outcome: Outcome,
        cx: &mut Context<Self>,
    ) {
        self.run.active = false;
        match outcome {
            Outcome::Done => {
                self.run.tasks.fill(TaskState::Done);
                self.run.target = 1.0;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(FINISH_BEAT_MS)).await;
                    this.update(cx, |this, cx| {
                        if this.args.display == Display::Passive && this.mode == Mode::Install {
                            // Mise à jour automatique : l'application repart toute seule.
                            this.launch_app();
                            cx.quit();
                        } else {
                            this.go(Step::Done, cx);
                        }
                    })
                    .ok();
                })
                .detach();
            }
            Outcome::Cancelled => {
                if self.closing || self.args.display == Display::Passive {
                    cx.quit();
                    return;
                }
                self.run = Run::new(self.run.tasks.len());
                self.go(Step::Welcome, cx);
            }
            Outcome::Failed(failure) => self.fail(failure, cx),
        }
        cx.notify();
    }

    fn fail(
        &mut self,
        failure: Failure,
        cx: &mut Context<Self>,
    ) {
        self.run.active = false;
        self.failure = Some(failure);
        self.go(Step::Error, cx);
    }

    /// « Annuler » pendant l'installation.
    pub fn cancel(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Some(cancel) = &self.run.cancel
            && self.run.active
        {
            cancel.request();
            self.run.cancelling = true;
            cx.notify();
        }
    }

    pub fn can_cancel(&self) -> bool {
        self.mode == Mode::Install && self.run.active && !self.run.cancelling
    }

    /// La fenêtre peut-elle se fermer ? Pas pendant un travail : on l'annule d'abord.
    fn request_close(
        &mut self,
        _cx: &mut Context<Self>,
    ) -> bool {
        if !self.run.active {
            return true;
        }
        if let Some(cancel) = &self.run.cancel {
            cancel.request();
            self.run.cancelling = true;
            self.closing = true;
        }
        false
    }

    /// Croix de la fenêtre : ferme, ou annule d'abord si un travail est en cours.
    pub fn close_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.request_close(cx) {
            window.remove_window();
        }
    }

    pub fn retry(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.start_run(cx);
    }

    /// « Terminer » : lance l'application si demandé, puis quitte.
    pub fn finish(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode == Mode::Install && self.launch_after {
            self.launch_app();
        }
        cx.quit();
    }

    fn launch_app(&self) {
        if self.simulated {
            return;
        }
        let exe = self.options.dir.join(mixtape_installer::engine::APP_EXE);
        // L'application est un processus à part : on ne l'attend pas. Si elle ne
        // démarre pas, l'installation est quand même réussie : rien à signaler.
        let _ = std::process::Command::new(exe).spawn();
    }

    pub fn copy_report(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(failure) = &self.failure else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(failure.report(&self.version)));
        self.copied = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn toggle_details(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.run.details = !self.run.details;
        cx.notify();
    }

    pub fn open_license(
        &self,
        cx: &mut Context<Self>,
    ) {
        cx.open_url(LICENSE_URL);
    }
}

/// Adresse de la licence du projet.
pub const LICENSE_URL: &str = "https://github.com/iSweat-exe/mixtape/blob/main/LICENSE";

/// Dossier d'installation à l'intérieur de `chosen` : `chosen` lui-même s'il
/// s'appelle déjà comme l'application, sinon un sous-dossier de ce nom.
pub fn dir_inside(chosen: PathBuf) -> PathBuf {
    if chosen.file_name().is_some_and(|n| n.eq_ignore_ascii_case(layout::APP_DIR)) {
        chosen
    } else {
        chosen.join(layout::APP_DIR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_folder_gets_the_app_subfolder() {
        let dir = dir_inside(PathBuf::from("D:\\Musique"));
        assert!(dir.ends_with(layout::APP_DIR));
        assert_eq!(dir.parent(), Some(std::path::Path::new("D:\\Musique")));
    }

    #[test]
    fn a_folder_already_named_like_the_app_is_kept() {
        let chosen = PathBuf::from("D:\\Musique").join(layout::APP_DIR);
        assert_eq!(dir_inside(chosen.clone()), chosen);
        let upper = PathBuf::from("D:\\Musique").join(layout::APP_DIR.to_uppercase());
        assert_eq!(dir_inside(upper.clone()), upper, "la casse ne compte pas sous Windows");
    }

    #[test]
    fn display_catches_up_with_the_target_without_overshooting() {
        let mut run = Run::new(5);
        run.target = 0.8;
        let mut now = run.last_frame;
        let mut previous = 0.0;
        for _ in 0..600 {
            now += Duration::from_millis(16);
            run.advance_display(now);
            assert!(run.shown >= previous && run.shown <= 0.8);
            previous = run.shown;
        }
        assert!((run.shown - 0.8).abs() < 1e-3);
    }

    #[test]
    fn display_stops_asking_for_frames_once_arrived() {
        let mut run = Run::new(5);
        run.target = 1.0;
        let mut now = run.last_frame;
        let mut frames = 0;
        loop {
            now += Duration::from_millis(16);
            frames += 1;
            if !run.advance_display(now) {
                break;
            }
            assert!(frames < 2000, "ne se stabilise jamais");
        }
        assert_eq!(run.shown, 1.0, "tombe exactement sur la cible");
    }

    #[test]
    fn a_long_pause_does_not_make_the_bar_jump() {
        let mut run = Run::new(5);
        run.target = 1.0;
        run.advance_display(run.last_frame + Duration::from_secs(30));
        assert!(run.shown < 0.35, "un seul pas plafonné : {}", run.shown);
    }

    #[test]
    fn no_time_estimate_before_the_start_is_reliable() {
        let mut run = Run::new(5);
        assert_eq!(run.remaining(), None);
        run.shown = 0.05;
        assert_eq!(run.remaining(), None);
        run.shown = 1.0;
        assert_eq!(run.remaining(), None, "terminé : rien à estimer");
        run.shown = 0.5;
        assert!(run.remaining().is_some());
    }

    #[test]
    fn license_points_at_the_project() {
        assert!(LICENSE_URL.starts_with("https://github.com/"));
        assert!(LICENSE_URL.ends_with("/LICENSE"));
    }
}
