//! Désinstallation : ne supprime que ce que le manifeste de l'installation liste.
//!
//! Lancer `--uninstall` depuis un dossier quelconque (Téléchargements, Bureau…)
//! ne doit jamais effacer autre chose que mixtape : sans manifeste valide, on
//! s'arrête. Les entrées du manifeste doivent être des chemins relatifs, sans `..`.

use std::fs::OpenOptions;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use super::{
    APP_EXE, Event, Failure, FailureKind, Integration, MANIFEST, Outcome, Services, TaskState,
    UNINSTALL_TASK_COUNT, UNINSTALLER, read_manifest,
};

/// Une installation existante, telle que son manifeste la décrit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub dir: PathBuf,
    pub version: String,
    /// Fichiers installés (relatifs au dossier), manifeste exclu.
    pub files: Vec<PathBuf>,
    pub services: Services,
}

impl Layout {
    /// Lit le manifeste de `dir`. `None` s'il n'y en a pas ou s'il est illisible.
    pub fn read(dir: &Path) -> Option<Self> {
        let entries = read_manifest(dir)?;
        let value = |key: &str| entries.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        let version = value("version")?.to_owned();
        let listed: Vec<&str> = value("services").unwrap_or("").split(',').collect();
        let services = Services {
            spotify: listed.contains(&"spotify"),
            ytmusic: listed.contains(&"ytmusic"),
            soundcloud: listed.contains(&"soundcloud"),
        };
        let files = entries
            .iter()
            .filter(|(k, _)| k == "file")
            .map(|(_, v)| PathBuf::from(v))
            .filter(|p| is_safe_relative(p) && p != Path::new(MANIFEST))
            .collect();
        Some(Self { dir: dir.to_path_buf(), version, files, services })
    }
}

/// Chemin relatif qui reste dans le dossier : ni racine, ni lecteur, ni `..`.
///
/// Hors Windows, `\` n'est pas un séparateur pour le système, mais un manifeste
/// venu de Windows l'emploie : on le refuse pour qu'un `..\x` ne passe pas.
pub(super) fn is_safe_relative(path: &Path) -> bool {
    let normal = |c: Component<'_>| match c {
        Component::Normal(name) => cfg!(windows) || !name.to_string_lossy().contains('\\'),
        _ => false,
    };
    path.components().all(normal) && path.components().count() > 0
}

/// Installation à désinstaller : celle qui contient l'exécutable en cours (le
/// désinstalleur copié par l'installation), sinon celle du registre.
pub fn find_layout(
    system: &dyn Integration,
    running_exe: Option<&Path>,
) -> Option<Layout> {
    running_exe
        .and_then(Path::parent)
        .and_then(Layout::read)
        .or_else(|| system.installed_location().and_then(|dir| Layout::read(&dir)))
}

/// Tout ce qu'il faut pour désinstaller.
#[derive(Debug)]
pub struct UninstallJob {
    pub layout: Layout,
    /// Garder playlists, thèmes et clé d'appareil.
    pub keep_data: bool,
    pub system: Arc<dyn Integration>,
    /// Données de l'utilisateur à retirer si `keep_data` est faux.
    pub user_data: Vec<PathBuf>,
    /// Exécutable en cours : le désinstalleur, qui ne peut pas s'effacer lui-même.
    pub running_exe: Option<PathBuf>,
}

/// Lance la désinstallation et termine toujours par [`Event::Finished`].
pub fn uninstall(
    job: &UninstallJob,
    emit: &dyn Fn(Event),
) {
    let outcome = match run(job, emit) {
        Ok(()) => Outcome::Done,
        Err(f) => Outcome::Failed(f),
    };
    emit(Event::Finished(outcome));
}

fn begin(
    emit: &dyn Fn(Event),
    task: usize,
) {
    emit(Event::Task(task, TaskState::Active));
}

fn end(
    emit: &dyn Fn(Event),
    task: usize,
) {
    emit(Event::Task(task, TaskState::Done));
    emit(Event::Progress((task + 1) as f32 / UNINSTALL_TASK_COUNT as f32));
}

fn run(
    job: &UninstallJob,
    emit: &dyn Fn(Event),
) -> Result<(), Failure> {
    let dir = &job.layout.dir;

    begin(emit, 0);
    ensure_not_running(&dir.join(APP_EXE))?;
    emit(Event::Log("mixtape is closed".into()));
    end(emit, 0);

    begin(emit, 1);
    match job.system.remove_shortcuts() {
        Ok(()) => emit(Event::Log("shortcuts removed".into())),
        Err(e) => emit(Event::Log(format!("shortcuts not removed: {e}"))),
    }
    end(emit, 1);

    begin(emit, 2);
    let running_here = job.running_exe.as_deref().is_some_and(|exe| exe.starts_with(dir));
    remove_files(job, running_here, emit)?;
    if !job.keep_data {
        remove_user_data(job, emit);
    }
    end(emit, 2);

    begin(emit, 3);
    if let Err(e) = job.system.unregister() {
        emit(Event::Log(format!("registry not cleaned: {e}")));
    }
    // Le manifeste part en dernier : tant qu'il existe, on peut relancer la désinstallation.
    remove_if_exists(&dir.join(MANIFEST))?;
    finish_folder(job, running_here);
    end(emit, 3);
    Ok(())
}

/// Un exécutable en cours d'utilisation ne s'ouvre pas en écriture sous Windows.
fn ensure_not_running(exe: &Path) -> Result<(), Failure> {
    if !exe.exists() {
        return Ok(());
    }
    match OpenOptions::new().write(true).open(exe) {
        Ok(_) => Ok(()),
        Err(e) => Err(Failure::new(FailureKind::InUse, exe, e.to_string())),
    }
}

fn remove_if_exists(path: &Path) -> Result<(), Failure> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Failure::from_io(&e, path)),
    }
}

fn remove_files(
    job: &UninstallJob,
    running_here: bool,
    emit: &dyn Fn(Event),
) -> Result<(), Failure> {
    let dir = &job.layout.dir;
    for relative in &job.layout.files {
        // Le désinstalleur en cours d'exécution est effacé après coup (voir `finish_folder`).
        if running_here && relative == Path::new(UNINSTALLER) {
            continue;
        }
        remove_if_exists(&dir.join(relative))?;
        emit(Event::Log(format!("remove {}", relative.display())));
    }
    // Dossiers vides, du plus profond au plus haut ; un dossier qui contient encore
    // des fichiers de l'utilisateur est laissé tel quel (`remove_dir` refuse).
    let mut folders: Vec<PathBuf> = job
        .layout
        .files
        .iter()
        .flat_map(|f| f.ancestors().skip(1).map(Path::to_path_buf).collect::<Vec<_>>())
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    folders.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    folders.dedup();
    for folder in folders {
        let _ = std::fs::remove_dir(dir.join(folder));
    }
    Ok(())
}

/// Efface les données de l'utilisateur, sauf ce qui contient le dossier
/// d'installation (jamais de suppression d'un parent de l'installation).
fn remove_user_data(
    job: &UninstallJob,
    emit: &dyn Fn(Event),
) {
    for entry in &job.user_data {
        if job.layout.dir.starts_with(entry) {
            continue;
        }
        let result = if entry.is_dir() {
            std::fs::remove_dir_all(entry)
        } else if entry.exists() {
            std::fs::remove_file(entry)
        } else {
            continue;
        };
        match result {
            Ok(()) => emit(Event::Log(format!("data removed: {}", entry.display()))),
            Err(e) => emit(Event::Log(format!("{} not removed: {e}", entry.display()))),
        }
    }
}

/// Retire le désinstalleur et le dossier s'il est vide.
fn finish_folder(
    job: &UninstallJob,
    running_here: bool,
) {
    let dir = &job.layout.dir;
    let uninstaller = dir.join(UNINSTALLER);
    if running_here {
        job.system.schedule_cleanup(dir, &uninstaller);
    } else {
        let _ = std::fs::remove_file(&uninstaller);
        let _ = std::fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::engine::{Cancel, InstallJob, NoIntegration, Options, install};
    use crate::payload::Payload;

    /// Installe pour de vrai (sans système) dans `target` et renvoie la disposition lue.
    fn installed(
        root: &Path,
        target: &Path,
    ) -> Layout {
        use std::io::Write;
        let zip_path = root.join("p.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("mixtape.exe", options).unwrap();
        writer.write_all(&[5u8; 1000]).unwrap();
        writer.start_file("locales/fr-FR/main.ftl", options).unwrap();
        writer.write_all(b"app-name = Mixtape\n").unwrap();
        writer.start_file("themes/aurora.toml", options).unwrap();
        writer.write_all(b"name = \"aurora\"\n").unwrap();
        writer.finish().unwrap();
        let lean = root.join("lean.exe");
        std::fs::write(&lean, [1u8; 100]).unwrap();
        let packed = root.join("setup.exe");
        crate::payload::write_payload(&lean, &zip_path, None, &packed).unwrap();
        let job = InstallJob {
            payload: Payload::from_file(&packed).unwrap(),
            options: Options::new(target.to_path_buf()),
            system: Arc::new(NoIntegration),
            key: None,
            cancel: Arc::new(Cancel::default()),
            version: "0.4.0".into(),
        };
        install(&job, &|_| {});
        Layout::read(target).expect("manifeste écrit par l'installation")
    }

    fn job(
        layout: Layout,
        keep_data: bool,
        user_data: Vec<PathBuf>,
    ) -> UninstallJob {
        UninstallJob {
            layout,
            keep_data,
            system: Arc::new(NoIntegration),
            user_data,
            running_exe: None,
        }
    }

    fn run_job(job: &UninstallJob) -> (Vec<Event>, Outcome) {
        let events = Mutex::new(Vec::new());
        uninstall(job, &|e| events.lock().unwrap().push(e));
        let events = events.into_inner().unwrap();
        let outcome = match events.last() {
            Some(Event::Finished(o)) => o.clone(),
            other => panic!("pas d'événement final : {other:?}"),
        };
        (events, outcome)
    }

    #[test]
    fn layout_reads_version_services_and_files() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        assert_eq!(layout.version, "0.4.0");
        assert_eq!(layout.services, Services::default());
        assert!(layout.files.contains(&PathBuf::from("mixtape.exe")));
        assert!(layout.files.contains(&PathBuf::from(UNINSTALLER)));
        assert!(!layout.files.contains(&PathBuf::from(MANIFEST)));
    }

    #[test]
    fn removes_everything_installed_and_the_empty_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        let (events, outcome) = run_job(&job(layout, true, Vec::new()));
        assert_eq!(outcome, Outcome::Done);
        assert!(!target.exists(), "dossier vide laissé : {:?}", std::fs::read_dir(&target).ok());
        for task in 0..UNINSTALL_TASK_COUNT {
            assert!(events.contains(&Event::Task(task, TaskState::Done)));
        }
    }

    #[test]
    fn user_files_in_the_install_folder_survive() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        std::fs::write(target.join("mes-notes.txt"), b"important").unwrap();
        std::fs::write(target.join("locales").join("perso.ftl"), b"x").unwrap();
        let (_, outcome) = run_job(&job(layout, true, Vec::new()));
        assert_eq!(outcome, Outcome::Done);
        assert_eq!(std::fs::read(target.join("mes-notes.txt")).unwrap(), b"important");
        assert!(target.join("locales").join("perso.ftl").exists());
        assert!(!target.join(APP_EXE).exists());
        assert!(!target.join("themes").exists(), "dossier vide à nous : retiré");
    }

    #[test]
    fn manifest_cannot_point_outside_the_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        std::fs::create_dir_all(&target).unwrap();
        let victim = tmp.path().join("victime.txt");
        std::fs::write(&victim, b"ne pas toucher").unwrap();
        let absolute = victim.display().to_string();
        let text = format!(
            "version=0.4.0\nfile=..\\victime.txt\nfile=../victime.txt\nfile={absolute}\nfile=ok.txt\n"
        );
        std::fs::write(target.join(MANIFEST), text).unwrap();
        std::fs::write(target.join("ok.txt"), b"a nous").unwrap();
        let layout = Layout::read(&target).unwrap();
        assert_eq!(layout.files, vec![PathBuf::from("ok.txt")]);
        let (_, outcome) = run_job(&job(layout, true, Vec::new()));
        assert_eq!(outcome, Outcome::Done);
        assert_eq!(std::fs::read(&victim).unwrap(), b"ne pas toucher");
        assert!(!target.join("ok.txt").exists());
    }

    #[test]
    fn a_folder_without_manifest_is_not_an_installation() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("document.docx"), b"x").unwrap();
        assert!(Layout::read(tmp.path()).is_none());
        let exe = tmp.path().join("mixtape-setup.exe");
        assert!(find_layout(&NoIntegration, Some(&exe)).is_none());
        assert!(tmp.path().join("document.docx").exists());
    }

    #[test]
    fn find_layout_prefers_the_folder_of_the_running_uninstaller() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        let found = find_layout(&NoIntegration, Some(&target.join(UNINSTALLER))).unwrap();
        assert_eq!(found, layout);
    }

    #[test]
    fn keeping_data_leaves_user_data_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        let data = tmp.path().join("roaming").join("mixtape");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("settings.toml"), b"x").unwrap();
        let (_, outcome) = run_job(&job(layout, true, vec![data.clone()]));
        assert_eq!(outcome, Outcome::Done);
        assert!(data.join("settings.toml").exists());
    }

    #[test]
    fn dropping_data_removes_listed_entries_only() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        let data = tmp.path().join("roaming").join("mixtape");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("settings.toml"), b"x").unwrap();
        let index = tmp.path().join("cache-index.json");
        std::fs::write(&index, b"{}").unwrap();
        let other = tmp.path().join("roaming").join("autre-app");
        std::fs::create_dir_all(&other).unwrap();
        let (_, outcome) = run_job(&job(layout, false, vec![data.clone(), index.clone()]));
        assert_eq!(outcome, Outcome::Done);
        assert!(!data.exists());
        assert!(!index.exists());
        assert!(other.exists(), "les voisins ne sont pas touchés");
    }

    #[test]
    fn never_deletes_a_folder_that_contains_the_installation() {
        let tmp = tempfile::tempdir().unwrap();
        // Cas par défaut sous Windows : le cache est le dossier d'installation.
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        std::fs::write(target.join("gardé.txt"), b"x").unwrap();
        let (_, outcome) =
            run_job(&job(layout, false, vec![target.clone(), tmp.path().to_path_buf()]));
        assert_eq!(outcome, Outcome::Done);
        assert!(target.join("gardé.txt").exists());
    }

    #[test]
    fn the_running_uninstaller_is_left_for_the_deferred_cleanup() {
        #[derive(Debug)]
        struct Spy(Mutex<Vec<(PathBuf, PathBuf)>>);
        impl Integration for Spy {
            fn create_shortcuts(
                &self,
                _: &Path,
                _: bool,
                _: bool,
            ) -> io::Result<()> {
                Ok(())
            }
            fn remove_shortcuts(&self) -> io::Result<()> {
                Ok(())
            }
            fn register(
                &self,
                _: &super::super::Registration<'_>,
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
                dir: &Path,
                uninstaller: &Path,
            ) {
                self.0.lock().unwrap().push((dir.to_path_buf(), uninstaller.to_path_buf()));
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        let spy = Arc::new(Spy(Mutex::new(Vec::new())));
        let job = UninstallJob {
            layout,
            keep_data: true,
            system: spy.clone(),
            user_data: Vec::new(),
            running_exe: Some(target.join(UNINSTALLER)),
        };
        let (_, outcome) = run_job(&job);
        assert_eq!(outcome, Outcome::Done);
        assert!(target.join(UNINSTALLER).exists(), "en cours d'exécution : effacé après coup");
        assert!(!target.join(MANIFEST).exists());
        assert!(!target.join(APP_EXE).exists());
        let calls = spy.0.lock().unwrap();
        assert_eq!(calls.as_slice(), &[(target.clone(), target.join(UNINSTALLER))]);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_to_uninstall_while_the_app_is_running() {
        use std::os::windows::fs::OpenOptionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mixtape");
        let layout = installed(tmp.path(), &target);
        // Comme un exécutable en cours : ouvert en lecture seule partagée.
        let _running =
            OpenOptions::new().read(true).share_mode(1).open(target.join(APP_EXE)).unwrap();
        let (_, outcome) = run_job(&job(layout, true, Vec::new()));
        match outcome {
            Outcome::Failed(f) => assert_eq!(f.kind, FailureKind::InUse),
            other => panic!("échec attendu : {other:?}"),
        }
        assert!(target.join(MANIFEST).exists(), "rien n'a été supprimé");
        assert!(target.join("locales").join("fr-FR").join("main.ftl").exists());
    }
}
