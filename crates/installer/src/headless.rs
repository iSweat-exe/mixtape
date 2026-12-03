//! Windowless execution (`/S`, `--silent`) and option choice shared with automatic updates
//! (`/P`).
//!
//! Everything that touches the machine goes through [`Env`]: tests plug in a fake system
//! and temporary folders.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::engine::{
    Cancel, Event, Failure, FailureKind, InstallJob, Integration, Layout, NoIntegration, Options,
    Outcome, SystemIntegration, UninstallJob, find_layout, install, uninstall,
};
use crate::flow::{Args, Display, Mode};
use crate::payload::{self, Payload};

/// Everything a run needs from the outside world.
pub struct Env {
    pub system: Arc<dyn Integration>,
    pub payload: Option<Payload>,
    pub key: Option<[u8; 32]>,
    /// Running executable (the uninstaller itself).
    pub running_exe: Option<PathBuf>,
    pub user_data: Vec<PathBuf>,
    pub version: String,
    /// Receives the log lines and the result.
    pub log: Box<dyn Fn(&str) + Send + Sync>,
}

impl std::fmt::Debug for Env {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Env").field("version", &self.version).finish_non_exhaustive()
    }
}

/// Options of an installation: forced folder, otherwise that of the existing installation,
/// otherwise the default folder. An update without questions (`/P`, `/S`) keeps the services
/// already chosen and does not recreate shortcuts the user may have removed.
pub fn options_for(
    installed: Option<&Layout>,
    args: &Args,
) -> Options {
    let dir = args
        .dir
        .clone()
        .unwrap_or_else(|| crate::paths::default_install_dir(installed.map(|l| l.dir.clone())));
    let mut options = Options::new(dir);
    if let Some(layout) = installed {
        options.services = layout.services;
        if args.display != Display::Full {
            options.desktop_shortcut = false;
            options.start_menu_shortcut = false;
        }
    }
    options
}

/// Exit code: 0 success, 1 failure or cancellation.
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILED: i32 = 1;

/// Runs the installation or uninstallation without UI.
pub fn run(
    args: &Args,
    env: Env,
) -> i32 {
    match args.mode {
        Mode::Install => run_install(args, env),
        Mode::Uninstall => run_uninstall(args, env),
    }
}

fn report(
    env: &Env,
    outcome: &Outcome,
) -> i32 {
    match outcome {
        Outcome::Done => EXIT_OK,
        Outcome::Cancelled => {
            (env.log)("cancelled");
            EXIT_FAILED
        }
        Outcome::Failed(failure) => {
            (env.log)(&failure.report(&env.version));
            EXIT_FAILED
        }
    }
}

/// Runs `work` and records the end; the engine always ends with `Finished`.
fn drive(
    env: &Env,
    work: impl FnOnce(&dyn Fn(Event)),
) -> Outcome {
    let outcome = Mutex::new(None);
    work(&|event| match event {
        Event::Log(line) => (env.log)(&line),
        Event::Finished(result) => {
            if let Ok(mut slot) = outcome.lock() {
                *slot = Some(result);
            }
        }
        Event::Task(..) | Event::Progress(_) => {}
    });
    let finished = outcome.lock().ok().and_then(|mut slot| slot.take());
    // An engine that returns without concluding is a bug: never take it for a success.
    finished.unwrap_or_else(|| {
        Outcome::Failed(Failure::new(FailureKind::Other, "", "engine ended without a result"))
    })
}

fn run_install(
    args: &Args,
    mut env: Env,
) -> i32 {
    let installed = env.system.installed_location().and_then(|dir| Layout::read(&dir));
    let options = options_for(installed.as_ref(), args);
    let job = InstallJob {
        payload: env.payload.take(),
        options,
        system: env.system.clone(),
        key: env.key,
        cancel: Arc::new(Cancel::default()),
        version: env.version.clone(),
    };
    let outcome = drive(&env, |emit| install(&job, emit));
    report(&env, &outcome)
}

fn run_uninstall(
    args: &Args,
    env: Env,
) -> i32 {
    let Some(layout) = find_layout(&*env.system, env.running_exe.as_deref()) else {
        let failure = Failure::new(FailureKind::NotInstalled, "", "no installation found");
        return report(&env, &Outcome::Failed(failure));
    };
    let job = UninstallJob {
        layout,
        // Without questions, data is kept unless explicitly requested (`--purge`).
        keep_data: !args.purge,
        system: env.system.clone(),
        user_data: env.user_data.clone(),
        running_exe: env.running_exe.clone(),
    };
    let outcome = drive(&env, |emit| uninstall(&job, emit));
    report(&env, &outcome)
}

/// Real environment of this machine.
pub fn real_env(args: &Args) -> Env {
    let payload = Payload::from_current_exe().ok().flatten();
    // Without a payload (development build), the installation is a simulation.
    let simulate = args.mode == Mode::Install && payload.is_none();
    let system: Arc<dyn Integration> =
        if simulate { Arc::new(NoIntegration) } else { Arc::new(SystemIntegration) };
    Env {
        system,
        payload,
        key: payload::embedded_public_key(),
        running_exe: std::env::current_exe().ok(),
        user_data: mixtape_core::layout::user_data_entries(),
        version: crate::VERSION.to_owned(),
        log: Box::new(log_line),
    }
}

/// Log of a command-line program.
#[allow(clippy::print_stderr)]
fn log_line(line: &str) {
    eprintln!("mixtape-setup: {line}");
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Mutex;

    use super::*;
    use crate::engine::{MANIFEST, Services, UNINSTALLER};

    /// Fake system that records what it is asked to do.
    #[derive(Debug, Default)]
    struct Spy {
        installed: Mutex<Option<PathBuf>>,
        calls: Mutex<Vec<String>>,
    }

    impl Integration for Spy {
        fn create_shortcuts(
            &self,
            _: &std::path::Path,
            desktop: bool,
            start_menu: bool,
        ) -> std::io::Result<()> {
            self.calls.lock().unwrap().push(format!("shortcuts {desktop} {start_menu}"));
            Ok(())
        }

        fn remove_shortcuts(&self) -> std::io::Result<()> {
            self.calls.lock().unwrap().push("remove-shortcuts".into());
            Ok(())
        }

        fn register(
            &self,
            registration: &crate::engine::Registration<'_>,
        ) -> std::io::Result<()> {
            *self.installed.lock().unwrap() = Some(registration.dir.to_path_buf());
            self.calls.lock().unwrap().push("register".into());
            Ok(())
        }

        fn unregister(&self) -> std::io::Result<()> {
            *self.installed.lock().unwrap() = None;
            self.calls.lock().unwrap().push("unregister".into());
            Ok(())
        }

        fn installed_location(&self) -> Option<PathBuf> {
            self.installed.lock().unwrap().clone()
        }

        fn schedule_cleanup(
            &self,
            _: &std::path::Path,
            _: &std::path::Path,
        ) {
        }
    }

    fn make_payload(dir: &std::path::Path) -> Payload {
        use std::io::Write;
        let zip_path = dir.join("p.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("mixtape.exe", options).unwrap();
        writer.write_all(&[5u8; 4096]).unwrap();
        writer.finish().unwrap();
        let lean = dir.join("lean.exe");
        std::fs::write(&lean, [1u8; 512]).unwrap();
        let packed = dir.join("setup.exe");
        payload::write_payload(&lean, &zip_path, None, &packed).unwrap();
        Payload::from_file(&packed).unwrap().unwrap()
    }

    fn env(
        system: Arc<dyn Integration>,
        payload: Option<Payload>,
        running: Option<PathBuf>,
    ) -> (Env, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = lines.clone();
        let env = Env {
            system,
            payload,
            key: None,
            running_exe: running,
            user_data: Vec::new(),
            version: "1.2.3".into(),
            log: Box::new(move |line| sink.lock().unwrap().push(line.to_owned())),
        };
        (env, lines)
    }

    fn args(list: &[&str]) -> Args {
        Args::parse(list.iter().map(|s| (*s).to_owned())).unwrap()
    }

    #[test]
    fn silent_install_writes_the_application_and_exits_zero() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("apps").join("mixtape");
        let spy = Arc::new(Spy::default());
        let (env, _) = env(spy.clone(), Some(payload), None);
        let a = args(&["--silent", "--dir", target.to_str().unwrap()]);
        assert_eq!(run(&a, env), EXIT_OK);
        assert!(target.join("mixtape.exe").is_file());
        assert!(target.join(MANIFEST).is_file());
        assert!(target.join(UNINSTALLER).is_file());
        assert!(spy.calls.lock().unwrap().iter().any(|c| c == "register"));
    }

    #[test]
    fn silent_install_into_an_unwritable_place_fails_with_a_code() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        // A file in place of the parent folder: nothing can be created inside it.
        let blocker = tmp.path().join("file");
        std::fs::write(&blocker, b"x").unwrap();
        let target = blocker.join("mixtape");
        let (env, lines) = env(Arc::new(NoIntegration), Some(payload), None);
        let a = args(&["--silent", "--dir", target.to_str().unwrap()]);
        assert_eq!(run(&a, env), EXIT_FAILED);
        let log = lines.lock().unwrap().join("\n");
        assert!(log.contains("INS-"), "the error code is logged: {log}");
        assert!(!target.exists(), "nothing was created");
    }

    #[test]
    fn silent_update_reuses_the_installed_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("kept").join("mixtape");
        let spy = Arc::new(Spy::default());
        // First installation.
        let first = make_payload(tmp.path());
        let (e, _) = env(spy.clone(), Some(first), None);
        assert_eq!(run(&args(&["--silent", "--dir", target.to_str().unwrap()]), e), EXIT_OK);
        // Update without `--dir`: it falls back to the same folder.
        let second_dir = tmp.path().join("second");
        std::fs::create_dir_all(&second_dir).unwrap();
        let second = make_payload(&second_dir);
        let (e, _) = env(spy.clone(), Some(second), None);
        assert_eq!(run(&args(&["/P", "/S"]), e), EXIT_OK);
        assert_eq!(spy.installed.lock().unwrap().as_deref(), Some(target.as_path()));
        assert!(target.join("mixtape.exe").is_file());
    }

    #[test]
    fn a_passive_update_does_not_recreate_shortcuts() {
        let layout = Layout {
            dir: PathBuf::from("D:\\x\\mixtape"),
            version: "0.1.0".into(),
            files: Vec::new(),
            services: Services { spotify: false, ytmusic: true, soundcloud: false },
        };
        let passive = options_for(Some(&layout), &args(&["/P"]));
        assert!(!passive.desktop_shortcut && !passive.start_menu_shortcut);
        assert_eq!(passive.dir, layout.dir);
        assert_eq!(passive.services, layout.services, "services already chosen are kept");
        // In full mode, the user sees and chooses: default values.
        let full = options_for(Some(&layout), &args(&[]));
        assert!(full.desktop_shortcut && full.start_menu_shortcut);
        // A first installation creates the shortcuts even without questions.
        let fresh = options_for(None, &args(&["/S"]));
        assert!(fresh.desktop_shortcut && fresh.start_menu_shortcut);
    }

    #[test]
    fn an_explicit_folder_beats_the_installed_one() {
        let layout = Layout {
            dir: PathBuf::from("D:\\old\\mixtape"),
            version: "0.1.0".into(),
            files: Vec::new(),
            services: Services::default(),
        };
        let options = options_for(Some(&layout), &args(&["--dir", "E:\\new\\mixtape"]));
        assert_eq!(options.dir, PathBuf::from("E:\\new\\mixtape"));
    }

    #[test]
    fn silent_uninstall_removes_only_what_was_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let spy = Arc::new(Spy::default());
        let payload = make_payload(tmp.path());
        let (e, _) = env(spy.clone(), Some(payload), None);
        assert_eq!(run(&args(&["--silent", "--dir", target.to_str().unwrap()]), e), EXIT_OK);
        // A user file in the folder: it must survive.
        std::fs::write(target.join("notes.txt"), b"mine").unwrap();

        let running = target.join(UNINSTALLER);
        let (e, _) = env(spy.clone(), None, Some(running));
        assert_eq!(run(&args(&["--uninstall", "--silent"]), e), EXIT_OK);
        assert!(!target.join("mixtape.exe").exists());
        assert!(!target.join(MANIFEST).exists());
        assert!(target.join("notes.txt").is_file(), "foreign file kept");
        assert!(spy.calls.lock().unwrap().iter().any(|c| c == "unregister"));
    }

    #[test]
    fn uninstall_without_an_installation_fails_cleanly() {
        let tmp = tempfile::tempdir().unwrap();
        let (e, lines) =
            env(Arc::new(Spy::default()), None, Some(tmp.path().join("uninstall.exe")));
        assert_eq!(run(&args(&["--uninstall", "--silent"]), e), EXIT_FAILED);
        assert!(lines.lock().unwrap().join("\n").contains("INS-0010"));
    }

    #[test]
    fn silent_uninstall_keeps_user_data_unless_purged() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let data = tmp.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("playlist.json"), b"{}").unwrap();
        let spy = Arc::new(Spy::default());

        let install_again = |spy: &Arc<Spy>| {
            let payload = make_payload(tmp.path());
            let (e, _) = env(spy.clone(), Some(payload), None);
            assert_eq!(run(&args(&["--silent", "--dir", target.to_str().unwrap()]), e), EXIT_OK);
        };
        let uninstall_with = |extra: &[&str], spy: &Arc<Spy>| {
            let (mut e, _) = env(spy.clone(), None, Some(target.join(UNINSTALLER)));
            e.user_data = vec![data.clone()];
            let mut list = vec!["--uninstall", "--silent"];
            list.extend_from_slice(extra);
            assert_eq!(run(&args(&list), e), EXIT_OK);
        };

        install_again(&spy);
        uninstall_with(&[], &spy);
        assert!(data.join("playlist.json").is_file(), "data kept by default");

        install_again(&spy);
        uninstall_with(&["--purge"], &spy);
        assert!(!data.exists(), "--purge removes them");
    }

    #[test]
    fn simulation_without_a_payload_touches_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let (e, _) = env(Arc::new(NoIntegration), None, None);
        assert_eq!(run(&args(&["--silent", "--dir", target.to_str().unwrap()]), e), EXIT_OK);
        assert!(!target.exists());
    }

    #[test]
    fn exit_codes_differ() {
        let codes: BTreeSet<i32> = [EXIT_OK, EXIT_FAILED].into_iter().collect();
        assert_eq!(codes.len(), 2);
    }
}
