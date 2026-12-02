//! Intégration au système : raccourcis, liens `mixtape://`, démarrage de Windows,
//! entrée « Applications installées ». Derrière un trait pour que les tests (et le
//! mode démonstration) ne touchent ni au bureau ni au registre.

use std::io;
use std::path::{Path, PathBuf};

/// Ce qu'il faut enregistrer pour une installation.
#[derive(Debug, Clone, Copy)]
pub struct Registration<'a> {
    pub exe: &'a Path,
    pub dir: &'a Path,
    pub uninstaller: &'a Path,
    pub version: &'a str,
    pub size_kb: u32,
    /// Liens `mixtape://` ouverts par l'application.
    pub protocol: bool,
    /// Lancement à l'ouverture de session.
    pub autostart: bool,
}

pub trait Integration: Send + Sync + std::fmt::Debug {
    /// Crée les raccourcis demandés vers `exe`.
    fn create_shortcuts(
        &self,
        exe: &Path,
        desktop: bool,
        start_menu: bool,
    ) -> io::Result<()>;
    fn remove_shortcuts(&self) -> io::Result<()>;
    /// Liens, démarrage automatique et entrée de désinstallation.
    fn register(
        &self,
        registration: &Registration<'_>,
    ) -> io::Result<()>;
    fn unregister(&self) -> io::Result<()>;
    /// Dossier de l'installation en cours, s'il y en a une.
    fn installed_location(&self) -> Option<PathBuf>;
    /// Supprime le désinstalleur (en cours d'exécution) et le dossier, une fois fermé.
    fn schedule_cleanup(
        &self,
        dir: &Path,
        uninstaller: &Path,
    );
}

/// Ne touche à rien : tests et mode démonstration.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoIntegration;

impl Integration for NoIntegration {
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

#[cfg(windows)]
pub use windows_impl::SystemIntegration;

#[cfg(not(windows))]
pub use other_impl::SystemIntegration;

#[cfg(windows)]
mod windows_impl {
    use std::io;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    use super::{Integration, Registration};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const SHORTCUT: &str = "Mixtape.lnk";
    const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mixtape";
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const PROTOCOL_KEY: &str = r"Software\Classes\mixtape";

    /// Intégration réelle : registre de l'utilisateur courant (aucun droit élevé requis).
    #[derive(Debug, Default, Clone, Copy)]
    pub struct SystemIntegration;

    fn desktop_shortcut() -> Option<PathBuf> {
        dirs::desktop_dir().map(|d| d.join(SHORTCUT))
    }

    fn start_menu_shortcut() -> Option<PathBuf> {
        dirs::data_dir().map(|d| {
            d.join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join(SHORTCUT)
        })
    }

    /// Chaîne littérale PowerShell : apostrophes doublées.
    fn ps_quote(s: &str) -> String {
        format!("'{}'", s.replace('\'', "''"))
    }

    fn not_found_ok(result: io::Result<()>) -> io::Result<()> {
        match result {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    impl Integration for SystemIntegration {
        fn create_shortcuts(
            &self,
            exe: &Path,
            desktop: bool,
            start_menu: bool,
        ) -> io::Result<()> {
            let mut links = Vec::new();
            if desktop {
                links.extend(desktop_shortcut());
            }
            if start_menu {
                links.extend(start_menu_shortcut());
            }
            if links.is_empty() {
                return Ok(());
            }
            let dir = exe.parent().unwrap_or(exe);
            let mut script = String::from("$w = New-Object -ComObject WScript.Shell;");
            for link in &links {
                if let Some(parent) = link.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                script.push_str(&format!(
                    "$s = $w.CreateShortcut({}); $s.TargetPath = {}; $s.WorkingDirectory = {}; \
                     $s.IconLocation = {}; $s.Description = 'Mixtape'; $s.Save();",
                    ps_quote(&link.to_string_lossy()),
                    ps_quote(&exe.to_string_lossy()),
                    ps_quote(&dir.to_string_lossy()),
                    ps_quote(&format!("{},0", exe.display())),
                ));
            }
            let status = Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
                .arg(script)
                .creation_flags(CREATE_NO_WINDOW)
                .status()?;
            if !status.success() || links.iter().any(|l| !l.exists()) {
                return Err(io::Error::other("création des raccourcis impossible"));
            }
            Ok(())
        }

        fn remove_shortcuts(&self) -> io::Result<()> {
            for link in [desktop_shortcut(), start_menu_shortcut()].into_iter().flatten() {
                not_found_ok(std::fs::remove_file(link))?;
            }
            Ok(())
        }

        fn register(
            &self,
            r: &Registration<'_>,
        ) -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let exe = r.exe.display();

            if r.protocol {
                let (key, _) = hkcu.create_subkey(PROTOCOL_KEY)?;
                key.set_value("", &"URL:Mixtape")?;
                key.set_value("URL Protocol", &"")?;
                let (icon, _) = key.create_subkey("DefaultIcon")?;
                icon.set_value("", &format!("{exe},0"))?;
                let (command, _) = key.create_subkey(r"shell\open\command")?;
                command.set_value("", &format!("\"{exe}\" \"%1\""))?;
            }
            if r.autostart {
                let (run, _) = hkcu.create_subkey(RUN_KEY)?;
                run.set_value("Mixtape", &format!("\"{exe}\""))?;
            }

            let (key, _) = hkcu.create_subkey(UNINSTALL_KEY)?;
            key.set_value("DisplayName", &"Mixtape")?;
            key.set_value("DisplayVersion", &r.version)?;
            key.set_value("Publisher", &"Mixtape")?;
            key.set_value("InstallLocation", &r.dir.display().to_string())?;
            key.set_value("DisplayIcon", &format!("{exe},0"))?;
            key.set_value(
                "UninstallString",
                &format!("\"{}\" --uninstall", r.uninstaller.display()),
            )?;
            key.set_value("EstimatedSize", &r.size_kb)?;
            key.set_value("NoModify", &1u32)?;
            key.set_value("NoRepair", &1u32)?;
            Ok(())
        }

        fn unregister(&self) -> io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            not_found_ok(hkcu.delete_subkey_all(PROTOCOL_KEY))?;
            not_found_ok(hkcu.delete_subkey_all(UNINSTALL_KEY))?;
            if let Ok(run) = hkcu.open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_SET_VALUE) {
                not_found_ok(run.delete_value("Mixtape"))?;
            }
            Ok(())
        }

        fn installed_location(&self) -> Option<PathBuf> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = hkcu.open_subkey_with_flags(UNINSTALL_KEY, KEY_READ).ok()?;
            let dir: String = key.get_value("InstallLocation").ok()?;
            let dir = PathBuf::from(dir);
            dir.is_dir().then_some(dir)
        }

        fn schedule_cleanup(
            &self,
            dir: &Path,
            uninstaller: &Path,
        ) {
            // Le désinstalleur est en cours d'exécution : on laisse `cmd` attendre
            // quelques secondes, puis effacer le fichier et le dossier (s'il est vide).
            let line = format!(
                "/C ping 127.0.0.1 -n 4 >nul & del /f /q \"{}\" & rmdir \"{}\"",
                uninstaller.display(),
                dir.display()
            );
            let _ = Command::new("cmd.exe")
                .raw_arg(line)
                .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
                .spawn();
        }
    }
}

#[cfg(not(windows))]
mod other_impl {
    use std::io;
    use std::path::{Path, PathBuf};

    use super::{Integration, Registration};

    /// Hors Windows, l'installeur n'intègre rien au système.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct SystemIntegration;

    impl Integration for SystemIntegration {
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
}
