//! Installation : vérification, copie, raccourcis, enregistrement, nettoyage.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{
    APP_EXE, Cancel, Event, Failure, FailureKind, Integration, MANIFEST, Options, Outcome,
    Registration, Step, Stop, TaskState, UNINSTALLER, create_dir_tracked, probe_directory,
    read_manifest, remove_created,
};
use crate::paths::{format_size, free_space};
use crate::payload::{Payload, Verification};

/// Poids de chaque étape dans la barre de progression ; la copie domine.
const WEIGHTS: [f32; 5] = [0.04, 0.80, 0.06, 0.06, 0.04];
const BACKUP_SUFFIX: &str = ".mixtape-old";

/// Tout ce qu'il faut pour installer. Sans charge utile : mode démonstration.
#[derive(Debug)]
pub struct InstallJob {
    pub payload: Option<Payload>,
    pub options: Options,
    pub system: Arc<dyn Integration>,
    /// Clé publique de vérification (`None` : version de développement).
    pub key: Option<[u8; 32]>,
    pub cancel: Arc<Cancel>,
    pub version: String,
}

/// Fichiers de démonstration : (chemin, octets).
const DEMO_FILES: [(&str, u64); 4] = [
    ("mixtape.exe", 39_946_240),
    ("locales/fr-FR/main.ftl", 14_336),
    ("locales/en-US/main.ftl", 13_312),
    ("themes/aurora.toml", 3_072),
];

/// Octets que l'installation va écrire : la charge utile et le désinstalleur, ou
/// la taille des fichiers de démonstration. L'interface l'affiche à l'accueil.
pub fn installed_size(payload: Option<&Payload>) -> u64 {
    match payload {
        Some(p) => p.unpacked_size() + p.lean_len(),
        None => DEMO_FILES.iter().map(|(_, n)| n).sum(),
    }
}

/// Journal de ce qu'on a fait, pour tout défaire.
#[derive(Debug, Default)]
struct Journal {
    created_files: Vec<PathBuf>,
    /// (fichier d'origine, sauvegarde) : renommés avant d'être remplacés.
    backups: Vec<(PathBuf, PathBuf)>,
    created_roots: Vec<PathBuf>,
    registered: bool,
    /// Une installation existait déjà : on ne retire ni raccourcis ni registre.
    was_installed: bool,
}

impl Journal {
    fn rollback(
        &self,
        system: &dyn Integration,
    ) {
        if self.registered && !self.was_installed {
            let _ = system.unregister();
            let _ = system.remove_shortcuts();
        }
        for file in &self.created_files {
            let _ = std::fs::remove_file(file);
        }
        for (original, backup) in &self.backups {
            let _ = std::fs::remove_file(original);
            let _ = std::fs::rename(backup, original);
        }
        remove_created(&self.created_roots);
    }
}

struct Progress<'a> {
    emit: &'a dyn Fn(Event),
    last: Instant,
}

impl Progress<'_> {
    fn start(
        &self,
        task: usize,
    ) {
        (self.emit)(Event::Task(task, TaskState::Active));
        (self.emit)(Event::Progress(base(task)));
    }

    fn finish(
        &self,
        task: usize,
    ) {
        (self.emit)(Event::Task(task, TaskState::Done));
        (self.emit)(Event::Progress(base(task) + WEIGHTS[task]));
    }

    /// Avancement dans l'étape, limité à ~60 messages par seconde.
    fn within(
        &mut self,
        task: usize,
        fraction: f32,
    ) {
        if self.last.elapsed() >= Duration::from_millis(16) || fraction >= 1.0 {
            self.last = Instant::now();
            (self.emit)(Event::Progress(base(task) + WEIGHTS[task] * fraction.clamp(0.0, 1.0)));
        }
    }

    fn log(
        &self,
        line: impl Into<String>,
    ) {
        (self.emit)(Event::Log(line.into()));
    }
}

fn base(task: usize) -> f32 {
    WEIGHTS[..task].iter().sum()
}

/// Lance l'installation et termine toujours par [`Event::Finished`].
pub fn install(
    job: &InstallJob,
    emit: &dyn Fn(Event),
) {
    let mut journal = Journal::default();
    let mut progress = Progress { emit, last: Instant::now() };
    let outcome = match run(job, &mut progress, &mut journal) {
        Ok(()) => Outcome::Done,
        Err(stop) => {
            journal.rollback(job.system.as_ref());
            match stop {
                Stop::Cancelled => Outcome::Cancelled,
                Stop::Failed(f) => Outcome::Failed(f),
            }
        }
    };
    emit(Event::Finished(outcome));
}

fn check_cancel(job: &InstallJob) -> Step {
    if job.cancel.is_requested() { Err(Stop::Cancelled) } else { Ok(()) }
}

fn run(
    job: &InstallJob,
    progress: &mut Progress<'_>,
    journal: &mut Journal,
) -> Step {
    let dir = &job.options.dir;
    journal.was_installed = job.system.installed_location().is_some();

    progress.start(0);
    verify(job, progress)?;
    check_cancel(job)?;
    progress.finish(0);

    progress.start(1);
    let previous = read_manifest(dir);
    journal.created_roots = probe_directory(dir)?;
    let total = installed_size(job.payload.as_ref());
    if let Some(free) = free_space(dir)
        && job.payload.is_some()
        && free < total + total / 10
    {
        return Err(Failure::from_io(&io::Error::from_raw_os_error(112), dir).into());
    }
    let files = match &job.payload {
        Some(p) => copy_payload(job, p, progress, journal)?,
        None => copy_demo(job, progress)?,
    };
    check_cancel(job)?;
    if job.payload.is_some() {
        write_manifest(job, &files, journal)?;
    } else {
        // Simulation : le dossier n'a servi qu'à prouver qu'on pouvait y écrire.
        remove_created(&journal.created_roots);
        journal.created_roots.clear();
    }
    progress.finish(1);

    // Passé ce point l'installation est presque finie : on ne l'interrompt plus.
    let exe = dir.join(APP_EXE);
    let size_kb = u32::try_from(total / 1024).unwrap_or(u32::MAX);

    progress.start(2);
    let real = job.payload.is_some();
    match job.system.create_shortcuts(
        &exe,
        real && job.options.desktop_shortcut,
        real && job.options.start_menu_shortcut,
    ) {
        Ok(()) => progress.log("shortcuts created"),
        // Sans raccourci, l'application reste utilisable : on le note sans échouer.
        Err(e) => progress.log(format!("shortcuts not created: {e}")),
    }
    progress.finish(2);

    progress.start(3);
    if real {
        let uninstaller = dir.join(UNINSTALLER);
        let registration = Registration {
            exe: &exe,
            dir,
            uninstaller: &uninstaller,
            version: &job.version,
            size_kb,
            protocol: job.options.protocol,
            autostart: job.options.autostart,
        };
        journal.registered = true;
        job.system
            .register(&registration)
            .map_err(|e| Failure::new(FailureKind::Registry, dir, e.to_string()))?;
        progress.log("mixtape:// links registered");
    }
    progress.finish(3);

    progress.start(4);
    cleanup(&previous, &files, dir, journal);
    progress.log("cleanup done");
    progress.finish(4);
    Ok(())
}

fn verify(
    job: &InstallJob,
    progress: &Progress<'_>,
) -> Step {
    let Some(payload) = &job.payload else {
        progress.log("demo mode: no payload, nothing is written");
        std::thread::sleep(Duration::from_millis(500));
        return Ok(());
    };
    let verdict = payload
        .verify(job.key.as_ref())
        .map_err(|e| Failure::new(FailureKind::Payload, payload.file(), e.to_string()))?;
    match verdict {
        Verification::Verified => {
            progress.log("signature ed25519 ok");
            Ok(())
        }
        Verification::NoKey => {
            progress.log("signature not checked (development build)");
            Ok(())
        }
        Verification::Unsigned | Verification::Invalid => {
            Err(Failure::new(FailureKind::Signature, payload.file(), format!("{verdict:?}")).into())
        }
    }
}

fn payload_error(e: &impl std::fmt::Display) -> Stop {
    Stop::Failed(Failure::new(FailureKind::Payload, "", e.to_string()))
}

/// Extrait la charge utile, puis copie le désinstalleur. Renvoie les chemins
/// relatifs installés.
fn copy_payload(
    job: &InstallJob,
    payload: &Payload,
    progress: &mut Progress<'_>,
    journal: &mut Journal,
) -> Step<Vec<PathBuf>> {
    let dir = &job.options.dir;
    let total = (payload.unpacked_size() + payload.lean_len()).max(1);
    let mut archive = payload.archive().map_err(|e| payload_error(&e))?;
    let mut done = 0u64;
    let mut installed = Vec::new();

    for entry in payload.entries() {
        check_cancel(job)?;
        let target = dir.join(&entry.path);
        if entry.is_dir {
            journal
                .created_roots
                .extend(create_dir_tracked(&target).map_err(|e| Failure::from_io(&e, &target))?);
            continue;
        }
        let mut file = archive.by_index(entry.index).map_err(|e| payload_error(&e))?;
        let verb = if entry.size > 1024 * 1024 { "extract" } else { "copy" };
        progress.log(format!("{verb} {} ({})", entry.path.display(), format_size(entry.size)));
        write_file(job, &target, &mut file, journal, &mut |n| {
            done += n;
            progress.within(1, done as f32 / total as f32);
        })?;
        installed.push(entry.path.clone());
    }

    // Le désinstalleur est l'installeur sans sa charge utile.
    let uninstaller = dir.join(UNINSTALLER);
    progress.log(format!("copy {UNINSTALLER} ({})", format_size(payload.lean_len())));
    let mut lean = std::fs::File::open(payload.file())
        .map_err(|e| Failure::from_io(&e, payload.file()))?
        .take(payload.lean_len());
    write_file(job, &uninstaller, &mut lean, journal, &mut |n| {
        done += n;
        progress.within(1, done as f32 / total as f32);
    })?;
    installed.push(PathBuf::from(UNINSTALLER));
    progress.within(1, 1.0);
    Ok(installed)
}

/// Écrit `source` dans `target` ; un fichier existant est mis de côté d'abord
/// (Windows permet de renommer un exécutable en cours d'utilisation, pas de l'écraser).
fn write_file(
    job: &InstallJob,
    target: &Path,
    source: &mut impl Read,
    journal: &mut Journal,
    on_bytes: &mut dyn FnMut(u64),
) -> Step {
    let io_err = |e: io::Error| Stop::Failed(Failure::from_io(&e, target));
    if let Some(parent) = target.parent() {
        journal.created_roots.extend(create_dir_tracked(parent).map_err(io_err)?);
    }
    if target.exists() {
        let mut backup = target.as_os_str().to_owned();
        backup.push(BACKUP_SUFFIX);
        let backup = PathBuf::from(backup);
        let _ = std::fs::remove_file(&backup);
        std::fs::rename(target, &backup).map_err(io_err)?;
        journal.backups.push((target.to_path_buf(), backup));
    }
    let mut out =
        io::BufWriter::with_capacity(256 * 1024, std::fs::File::create(target).map_err(io_err)?);
    journal.created_files.push(target.to_path_buf());
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        check_cancel(job)?;
        let n = source.read(&mut buf).map_err(|e| payload_error(&e))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(io_err)?;
        on_bytes(n as u64);
    }
    out.flush().map_err(io_err)?;
    Ok(())
}

/// Mode démonstration : simule la copie sans rien écrire (le dossier, lui, a
/// été vérifié pour de vrai).
fn copy_demo(
    job: &InstallJob,
    progress: &mut Progress<'_>,
) -> Step<Vec<PathBuf>> {
    let total: u64 = DEMO_FILES.iter().map(|(_, n)| n).sum();
    let mut done = 0u64;
    for (path, size) in DEMO_FILES {
        let verb = if size > 1024 * 1024 { "extract" } else { "copy" };
        progress.log(format!("{verb} {path} ({})", format_size(size)));
        let steps = (size * 90 / total).max(2);
        for _ in 0..steps {
            check_cancel(job)?;
            std::thread::sleep(Duration::from_millis(28));
            done += size / steps;
            progress.within(1, done as f32 / total as f32);
        }
    }
    progress.within(1, 1.0);
    Ok(Vec::new())
}

fn write_manifest(
    job: &InstallJob,
    files: &[PathBuf],
    journal: &mut Journal,
) -> Step {
    let path = job.options.dir.join(MANIFEST);
    let s = job.options.services;
    let services: Vec<&str> =
        [(s.spotify, "spotify"), (s.ytmusic, "ytmusic"), (s.soundcloud, "soundcloud")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect();
    let mut text = format!("version={}\nservices={}\n", job.version, services.join(","));
    for file in files.iter().chain([&PathBuf::from(MANIFEST)]) {
        text.push_str(&format!("file={}\n", file.display()));
    }
    if path.exists() {
        // Mis de côté comme les autres fichiers : si l'installation échoue plus loin,
        // l'ancienne version doit garder son manifeste (sans lui, plus de désinstallation).
        let mut backup = path.as_os_str().to_owned();
        backup.push(BACKUP_SUFFIX);
        let backup = PathBuf::from(backup);
        let _ = std::fs::remove_file(&backup);
        std::fs::rename(&path, &backup).map_err(|e| Failure::from_io(&e, &path))?;
        journal.backups.push((path.clone(), backup));
    }
    std::fs::write(&path, text).map_err(|e| Failure::from_io(&e, &path))?;
    journal.created_files.push(path);
    Ok(())
}

/// Retire les sauvegardes et les fichiers d'une version précédente que la
/// nouvelle ne livre plus. Les échecs sont sans importance : le prochain passage reprendra.
fn cleanup(
    previous: &Option<Vec<(String, String)>>,
    files: &[PathBuf],
    dir: &Path,
    journal: &Journal,
) {
    for (_, backup) in &journal.backups {
        let _ = std::fs::remove_file(backup);
    }
    if files.is_empty() {
        return;
    }
    let Some(previous) = previous else { return };
    for (key, value) in previous {
        let path = PathBuf::from(value);
        // Un manifeste ne peut jamais viser hors du dossier (`..`, chemin absolu, lecteur).
        if key == "file"
            && super::uninstall::is_safe_relative(&path)
            && !files.contains(&path)
            && path != Path::new(MANIFEST)
        {
            let _ = std::fs::remove_file(dir.join(&path));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::engine::{INSTALL_TASK_COUNT, NoIntegration};

    fn collect(job: &InstallJob) -> Vec<Event> {
        let events = Mutex::new(Vec::new());
        install(job, &|e| events.lock().unwrap().push(e));
        events.into_inner().unwrap()
    }

    fn outcome(events: &[Event]) -> &Outcome {
        match events.last() {
            Some(Event::Finished(o)) => o,
            other => panic!("pas d'événement final : {other:?}"),
        }
    }

    fn make_payload(dir: &Path) -> Payload {
        use std::io::Write;
        let zip_path = dir.join("p.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("mixtape.exe", options).unwrap();
        writer.write_all(&vec![5u8; 600_000]).unwrap();
        writer.start_file("locales/fr-FR/main.ftl", options).unwrap();
        writer.write_all(b"app-name = Mixtape\n").unwrap();
        writer.finish().unwrap();
        let lean = dir.join("lean.exe");
        std::fs::write(&lean, vec![1u8; 2000]).unwrap();
        let packed = dir.join("setup.exe");
        crate::payload::write_payload(&lean, &zip_path, None, &packed).unwrap();
        Payload::from_file(&packed).unwrap().unwrap()
    }

    fn job(
        payload: Option<Payload>,
        dir: PathBuf,
    ) -> InstallJob {
        InstallJob {
            payload,
            options: Options::new(dir),
            system: Arc::new(NoIntegration),
            key: None,
            cancel: Arc::new(Cancel::default()),
            version: "0.0.0-test".into(),
        }
    }

    #[test]
    fn installs_files_manifest_and_uninstaller() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("apps").join("mixtape");
        let events = collect(&job(Some(payload), target.clone()));
        assert_eq!(outcome(&events), &Outcome::Done);
        assert_eq!(std::fs::read(target.join("mixtape.exe")).unwrap().len(), 600_000);
        assert!(target.join("locales/fr-FR/main.ftl").is_file());
        assert_eq!(std::fs::read(target.join(UNINSTALLER)).unwrap().len(), 2000);
        let manifest = std::fs::read_to_string(target.join(MANIFEST)).unwrap();
        assert!(manifest.contains("file=mixtape.exe"));
        assert!(manifest.contains("services=spotify,ytmusic,soundcloud"));
        // La progression finit à 100 % et chaque étape passe à « fait ».
        let last = events.iter().rev().find_map(|e| match e {
            Event::Progress(p) => Some(*p),
            _ => None,
        });
        assert!((last.unwrap() - 1.0).abs() < 1e-4);
        for task in 0..INSTALL_TASK_COUNT {
            assert!(events.contains(&Event::Task(task, TaskState::Done)));
        }
    }

    #[test]
    fn cancelling_leaves_nothing_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("new").join("mixtape");
        let job = job(Some(payload), target.clone());
        job.cancel.request();
        let events = collect(&job);
        assert_eq!(outcome(&events), &Outcome::Cancelled);
        assert!(!tmp.path().join("new").exists());
    }

    #[test]
    fn reinstalling_replaces_files_and_drops_backups() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("mixtape");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("mixtape.exe"), b"old").unwrap();
        let events = collect(&job(Some(payload), target.clone()));
        assert_eq!(outcome(&events), &Outcome::Done);
        assert_eq!(std::fs::read(target.join("mixtape.exe")).unwrap().len(), 600_000);
        assert!(!target.join("mixtape.exe.mixtape-old").exists());
    }

    #[test]
    fn unwritable_target_fails_with_access_code_and_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        // Un fichier à la place du dossier : impossible d'y créer quoi que ce soit.
        let blocker = tmp.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let events = collect(&job(None, blocker.join("mixtape")));
        match outcome(&events) {
            Outcome::Failed(f) => assert!(f.kind.folder_related(), "{f:?}"),
            other => panic!("échec attendu : {other:?}"),
        }
        assert_eq!(std::fs::read(&blocker).unwrap(), b"x");
    }

    #[test]
    fn demo_mode_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let events = collect(&job(None, target.clone()));
        assert_eq!(outcome(&events), &Outcome::Done);
        // Le dossier a été éprouvé, puis laissé comme on l'a trouvé : absent.
        assert!(!target.join("mixtape.exe").exists());
        assert!(!target.exists(), "la simulation ne laisse rien derrière elle");
    }

    // --- Scénarios d'échec : l'installeur ne doit jamais laisser un état à moitié fait. ---

    /// Intégration espion : note les appels, peut refuser l'enregistrement.
    #[derive(Debug, Default)]
    struct Spy {
        fail_register: bool,
        installed: Option<PathBuf>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl Spy {
        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Integration for Spy {
        fn create_shortcuts(
            &self,
            _: &Path,
            _: bool,
            _: bool,
        ) -> io::Result<()> {
            self.calls.lock().unwrap().push("shortcuts");
            Ok(())
        }
        fn remove_shortcuts(&self) -> io::Result<()> {
            self.calls.lock().unwrap().push("remove_shortcuts");
            Ok(())
        }
        fn register(
            &self,
            _: &Registration<'_>,
        ) -> io::Result<()> {
            self.calls.lock().unwrap().push("register");
            if self.fail_register {
                Err(io::Error::new(io::ErrorKind::PermissionDenied, "registre refusé"))
            } else {
                Ok(())
            }
        }
        fn unregister(&self) -> io::Result<()> {
            self.calls.lock().unwrap().push("unregister");
            Ok(())
        }
        fn installed_location(&self) -> Option<PathBuf> {
            self.installed.clone()
        }
        fn schedule_cleanup(
            &self,
            _: &Path,
            _: &Path,
        ) {
        }
    }

    /// Charge utile à contenu choisi, éventuellement signée.
    fn payload_with(
        dir: &Path,
        files: &[(&str, &[u8])],
        key: Option<&ed25519_dalek::SigningKey>,
    ) -> Payload {
        use std::io::Write;
        let zip_path = dir.join("custom.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        for (name, bytes) in files {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
        let lean = dir.join("lean-custom.exe");
        std::fs::write(&lean, b"LEAN").unwrap();
        let packed = dir.join("custom-setup.exe");
        crate::payload::write_payload(&lean, &zip_path, key, &packed).unwrap();
        Payload::from_file(&packed).unwrap().unwrap()
    }

    fn job_with(
        payload: Payload,
        dir: PathBuf,
        system: Arc<dyn Integration>,
    ) -> InstallJob {
        InstallJob { system, ..job(Some(payload), dir) }
    }

    /// Arbre des fichiers d'un dossier, pour comparer avant et après.
    fn tree(dir: &Path) -> Vec<(PathBuf, u64)> {
        fn walk(
            base: &Path,
            dir: &Path,
            out: &mut Vec<(PathBuf, u64)>,
        ) {
            let Ok(read) = std::fs::read_dir(dir) else { return };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                } else {
                    let rel = path.strip_prefix(base).unwrap().to_path_buf();
                    out.push((rel, std::fs::metadata(&path).unwrap().len()));
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    #[test]
    fn a_registry_failure_on_a_fresh_install_leaves_nothing_and_undoes_the_integration() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("fresh").join("mixtape");
        let spy = Arc::new(Spy { fail_register: true, ..Spy::default() });
        let events = collect(&job_with(payload, target.clone(), spy.clone()));
        match outcome(&events) {
            Outcome::Failed(f) => assert_eq!(f.kind, FailureKind::Registry),
            other => panic!("échec attendu : {other:?}"),
        }
        assert!(!tmp.path().join("fresh").exists(), "aucun dossier créé ne doit rester");
        let calls = spy.calls();
        assert!(calls.contains(&"unregister") && calls.contains(&"remove_shortcuts"), "{calls:?}");
    }

    #[test]
    fn a_registry_failure_on_an_update_restores_the_previous_version_and_keeps_its_integration() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("mixtape");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("mixtape.exe"), b"previous build").unwrap();
        std::fs::write(target.join(MANIFEST), "version=0.0.1\nfile=mixtape.exe\n").unwrap();
        let before = tree(&target);

        let spy = Arc::new(Spy {
            fail_register: true,
            installed: Some(target.clone()),
            ..Spy::default()
        });
        let events = collect(&job_with(payload, target.clone(), spy.clone()));
        assert!(matches!(outcome(&events), Outcome::Failed(_)));
        // L'ancienne version tourne encore, et ses raccourcis/entrées ne sont pas touchés.
        assert_eq!(tree(&target), before);
        assert_eq!(std::fs::read(target.join("mixtape.exe")).unwrap(), b"previous build");
        let calls = spy.calls();
        assert!(
            !calls.contains(&"unregister") && !calls.contains(&"remove_shortcuts"),
            "{calls:?}"
        );
    }

    #[test]
    fn cancelling_in_the_middle_of_the_copy_restores_the_previous_version() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("mixtape");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("mixtape.exe"), b"previous build").unwrap();
        let job = job(Some(payload), target.clone());
        let cancel = job.cancel.clone();
        let events = Mutex::new(Vec::new());
        // L'utilisateur annule dès que la copie du premier fichier commence.
        install(&job, &|e| {
            if matches!(&e, Event::Log(line) if line.starts_with("copy mixtape.exe")) {
                cancel.request();
            }
            events.lock().unwrap().push(e);
        });
        let events = events.into_inner().unwrap();
        assert_eq!(outcome(&events), &Outcome::Cancelled);
        assert_eq!(std::fs::read(target.join("mixtape.exe")).unwrap(), b"previous build");
        assert_eq!(
            tree(&target).len(),
            1,
            "ni sauvegarde ni fichier à moitié copié : {:?}",
            tree(&target)
        );
    }

    #[test]
    fn an_update_removes_files_the_new_version_no_longer_ships_but_keeps_the_users_own() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        std::fs::create_dir_all(target.join("themes")).unwrap();
        std::fs::write(target.join("mixtape.exe"), b"old").unwrap();
        std::fs::write(target.join("themes/retired.toml"), b"old theme").unwrap();
        std::fs::write(target.join("notes-de-lutilisateur.txt"), b"mine").unwrap();
        std::fs::write(
            target.join(MANIFEST),
            "version=0.0.1\nservices=\nfile=mixtape.exe\nfile=themes/retired.toml\nfile=mixtape.manifest\n",
        )
        .unwrap();
        let payload = payload_with(
            tmp.path(),
            &[("mixtape.exe", b"new"), ("themes/aurora.toml", b"x")],
            None,
        );
        let events = collect(&job(Some(payload), target.clone()));
        assert_eq!(outcome(&events), &Outcome::Done);
        assert_eq!(std::fs::read(target.join("mixtape.exe")).unwrap(), b"new");
        assert!(target.join("themes/aurora.toml").is_file());
        assert!(
            !target.join("themes/retired.toml").exists(),
            "fichier retiré par la nouvelle version"
        );
        assert_eq!(std::fs::read(target.join("notes-de-lutilisateur.txt")).unwrap(), b"mine");
    }

    #[test]
    fn a_manifest_pointing_outside_the_folder_never_deletes_anything_there() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tmp.path().join("precious.txt");
        std::fs::write(&outside, b"do not touch").unwrap();
        let target = tmp.path().join("mixtape");
        std::fs::create_dir_all(&target).unwrap();
        let evil = format!("version=0.0.1\nfile={}\nfile=../precious.txt\n", outside.display());
        std::fs::write(target.join(MANIFEST), evil).unwrap();
        let payload = payload_with(tmp.path(), &[("mixtape.exe", b"new")], None);
        let events = collect(&job(Some(payload), target));
        assert_eq!(outcome(&events), &Outcome::Done);
        assert_eq!(std::fs::read(&outside).unwrap(), b"do not touch");
    }

    #[test]
    fn a_shortcut_failure_does_not_fail_the_installation() {
        #[derive(Debug)]
        struct NoShortcuts;
        impl Integration for NoShortcuts {
            fn create_shortcuts(
                &self,
                _: &Path,
                _: bool,
                _: bool,
            ) -> io::Result<()> {
                Err(io::Error::other("powershell indisponible"))
            }
            fn remove_shortcuts(&self) -> io::Result<()> {
                Ok(())
            }
            fn register(
                &self,
                _: &Registration<'_>,
            ) -> io::Result<()> {
                Ok(())
            }
            fn unregister(&self) -> io::Result<()> {
                Ok(())
            }
            fn installed_location(&self) -> Option<PathBuf> {
                None
            }
            fn schedule_cleanup(
                &self,
                _: &Path,
                _: &Path,
            ) {
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let payload = make_payload(tmp.path());
        let target = tmp.path().join("mixtape");
        let events = collect(&job_with(payload, target.clone(), Arc::new(NoShortcuts)));
        assert_eq!(outcome(&events), &Outcome::Done);
        assert!(target.join("mixtape.exe").is_file());
    }

    #[test]
    fn shortcuts_are_requested_only_as_chosen() {
        #[derive(Debug, Default)]
        struct Record(Mutex<Vec<(bool, bool)>>);
        impl Integration for Record {
            fn create_shortcuts(
                &self,
                _: &Path,
                desktop: bool,
                start_menu: bool,
            ) -> io::Result<()> {
                self.0.lock().unwrap().push((desktop, start_menu));
                Ok(())
            }
            fn remove_shortcuts(&self) -> io::Result<()> {
                Ok(())
            }
            fn register(
                &self,
                _: &Registration<'_>,
            ) -> io::Result<()> {
                Ok(())
            }
            fn unregister(&self) -> io::Result<()> {
                Ok(())
            }
            fn installed_location(&self) -> Option<PathBuf> {
                None
            }
            fn schedule_cleanup(
                &self,
                _: &Path,
                _: &Path,
            ) {
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let record = Arc::new(Record::default());
        let mut install_job =
            job_with(make_payload(tmp.path()), tmp.path().join("mixtape"), record.clone());
        install_job.options.desktop_shortcut = true;
        install_job.options.start_menu_shortcut = false;
        assert_eq!(outcome(&collect(&install_job)), &Outcome::Done);
        assert_eq!(*record.0.lock().unwrap(), vec![(true, false)]);
    }

    // --- Signature : une charge utile non conforme n'écrit rien du tout. ---

    fn signing_key(seed: u8) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
    }

    #[test]
    fn a_correctly_signed_payload_installs() {
        let tmp = tempfile::tempdir().unwrap();
        let key = signing_key(7);
        let payload = payload_with(tmp.path(), &[("mixtape.exe", b"exe")], Some(&key));
        let target = tmp.path().join("mixtape");
        let mut install_job = job(Some(payload), target.clone());
        install_job.key = Some(key.verifying_key().to_bytes());
        let events = collect(&install_job);
        assert_eq!(outcome(&events), &Outcome::Done);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Log(l) if l.contains("signature ed25519 ok")))
        );
    }

    #[test]
    fn a_payload_signed_with_another_key_is_refused_before_writing_anything() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = payload_with(tmp.path(), &[("mixtape.exe", b"exe")], Some(&signing_key(1)));
        let target = tmp.path().join("mixtape");
        let mut install_job = job(Some(payload), target.clone());
        install_job.key = Some(signing_key(2).verifying_key().to_bytes());
        match outcome(&collect(&install_job)) {
            Outcome::Failed(f) => assert_eq!(f.kind, FailureKind::Signature),
            other => panic!("échec attendu : {other:?}"),
        }
        assert!(!target.exists());
    }

    #[test]
    fn an_unsigned_payload_is_refused_when_the_installer_carries_a_key() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = payload_with(tmp.path(), &[("mixtape.exe", b"exe")], None);
        let target = tmp.path().join("mixtape");
        let mut install_job = job(Some(payload), target.clone());
        install_job.key = Some(signing_key(3).verifying_key().to_bytes());
        match outcome(&collect(&install_job)) {
            Outcome::Failed(f) => assert_eq!(f.kind, FailureKind::Signature),
            other => panic!("échec attendu : {other:?}"),
        }
        assert!(!target.exists());
    }

    #[test]
    fn a_tampered_payload_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let key = signing_key(9);
        let payload = payload_with(tmp.path(), &[("mixtape.exe", &[0xAB; 4096])], Some(&key));
        // On abîme un octet au milieu de l'archive, après la signature.
        let file = payload.file().to_path_buf();
        let mut bytes = std::fs::read(&file).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xFF;
        std::fs::write(&file, &bytes).unwrap();
        let target = tmp.path().join("mixtape");
        // Soit le fichier n'est plus lisible, soit la signature ne correspond plus : jamais d'installation.
        match Payload::from_file(&file) {
            Ok(Some(tampered)) => {
                let mut install_job = job(Some(tampered), target.clone());
                install_job.key = Some(key.verifying_key().to_bytes());
                assert!(matches!(outcome(&collect(&install_job)), Outcome::Failed(_)));
            }
            Ok(None) | Err(_) => {}
        }
        assert!(!target.join("mixtape.exe").exists());
    }

    #[test]
    fn the_manifest_lists_every_installed_file_including_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let payload =
            payload_with(tmp.path(), &[("mixtape.exe", b"e"), ("themes/a.toml", b"t")], None);
        assert_eq!(outcome(&collect(&job(Some(payload), target.clone()))), &Outcome::Done);
        let manifest = std::fs::read_to_string(target.join(MANIFEST)).unwrap();
        for expected in [
            "file=mixtape.exe",
            "file=themes/a.toml",
            &format!("file={UNINSTALLER}"),
            &format!("file={MANIFEST}"),
        ] {
            assert!(
                manifest.lines().any(|l| l.replace('\\', "/") == expected),
                "« {expected} » absent de {manifest}"
            );
        }
    }

    #[test]
    fn an_insufficient_disk_space_message_is_a_disk_full_failure() {
        // 112 = ERROR_DISK_FULL : c'est ce code que l'installeur lève quand il manque de place.
        let failure = Failure::from_io(&io::Error::from_raw_os_error(112), Path::new("C:/x"));
        assert_eq!(failure.kind, FailureKind::DiskFull);
        assert!(failure.kind.folder_related());
    }
}
