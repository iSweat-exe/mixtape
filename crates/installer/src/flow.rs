//! Installer flow, with nothing graphical: screens, transition direction, rail step, kind of
//! installation (new, update…) and command-line arguments. The UI (`ui`) only draws it;
//! anything that can go wrong is tested here.

use std::path::PathBuf;

use mixtape_core::version::Version;

/// What this run does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Install,
    Uninstall,
}

/// Installer screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Welcome (installation) or confirmation (uninstallation).
    Welcome,
    Options,
    Progress,
    Done,
    Error,
}

impl Step {
    pub const ALL: [Step; 5] =
        [Step::Welcome, Step::Options, Step::Progress, Step::Done, Step::Error];

    /// Name used by `--step` (development: open a screen directly).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Welcome => "welcome",
            Self::Options => "options",
            Self::Progress => "progress",
            Self::Done => "done",
            Self::Error => "error",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Rank in the flow: used to decide the direction of a transition.
    const fn order(self) -> u8 {
        match self {
            Self::Welcome => 0,
            Self::Options => 1,
            Self::Progress => 2,
            Self::Error => 3,
            Self::Done => 4,
        }
    }

    /// Sidebar rail step this screen lights up. The error stays on the step that failed;
    /// uninstallation has no options screen.
    pub const fn rail_index(
        self,
        mode: Mode,
    ) -> usize {
        match (mode, self) {
            (_, Self::Welcome) => 0,
            (Mode::Install, Self::Options) => 1,
            (Mode::Install, Self::Progress | Self::Error) => 2,
            (Mode::Install, Self::Done) => 3,
            // No options when uninstalling: if ever reached, stay on the confirmation.
            (Mode::Uninstall, Self::Options) => 0,
            (Mode::Uninstall, Self::Progress | Self::Error) => 1,
            (Mode::Uninstall, Self::Done) => 2,
        }
    }
}

/// Number of rail steps.
pub const fn rail_len(mode: Mode) -> usize {
    match mode {
        Mode::Install => 4,
        Mode::Uninstall => 3,
    }
}

/// Direction of a transition: the new screen arrives from the right (forward) or from the
/// left (back).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Back,
}

impl Direction {
    pub fn between(
        from: Step,
        to: Step,
    ) -> Self {
        // "Retry" restarts progress: it is going forward, even from the error.
        if to == Step::Progress || to.order() > from.order() { Self::Forward } else { Self::Back }
    }

    /// `+1` to go forward, `-1` to go back: multiplier for offsets.
    pub const fn sign(self) -> f32 {
        match self {
            Self::Forward => 1.0,
            Self::Back => -1.0,
        }
    }
}

/// Kind of installation, depending on what is already present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fresh,
    Update,
    Reinstall,
    Downgrade,
}

impl Kind {
    /// `installed`: version found on the machine; `bundled`: that of the installer. An
    /// unreadable version is treated as a fresh installation (we do not pretend to compare
    /// what we do not understand).
    pub fn classify(
        installed: Option<&str>,
        bundled: &str,
    ) -> Self {
        let Some(installed) = installed else { return Self::Fresh };
        match (Version::parse(installed), Version::parse(bundled)) {
            (Some(old), Some(new)) => match new.cmp(&old) {
                std::cmp::Ordering::Greater => Self::Update,
                std::cmp::Ordering::Equal => Self::Reinstall,
                std::cmp::Ordering::Less => Self::Downgrade,
            },
            _ => Self::Fresh,
        }
    }

    /// Suffix of the translation keys (`welcome-title-<suffix>`), empty for a fresh
    /// installation.
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Fresh => "",
            Self::Update => "-update",
            Self::Reinstall => "-reinstall",
            Self::Downgrade => "-downgrade",
        }
    }

    /// Key of the main button of the welcome screen.
    pub const fn button_key(self) -> &'static str {
        match self {
            Self::Fresh => "btn-install",
            Self::Update => "btn-update",
            Self::Reinstall => "btn-reinstall",
            Self::Downgrade => "btn-downgrade",
        }
    }
}

/// How the installer presents itself to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// Full window, with questions.
    Full,
    /// `/P`: window with progress bar, no questions; relaunches the application afterwards.
    Passive,
    /// `/S`: no window.
    Silent,
}

/// Command-line arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    pub display: Display,
    /// Forced folder (`--dir`, `/D=`).
    pub dir: Option<PathBuf>,
    /// Forced language (`--lang fr-FR`).
    pub lang: Option<String>,
    /// Screen to open directly (development).
    pub step: Option<Step>,
    /// Launch the application once the installation is done.
    pub launch: bool,
    /// Uninstallation: also remove the user's data (`--purge`).
    pub purge: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            mode: Mode::Install,
            display: Display::Full,
            dir: None,
            lang: None,
            step: None,
            launch: false,
            purge: false,
        }
    }
}

impl Args {
    /// Reads the arguments (without the program name). Options exist as `--option` and, for
    /// those of classic Windows installers, as `/O`.
    pub fn parse<I>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut out = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            // `--name=value` and `/D=value`.
            let (flag, inline) = match arg.split_once('=') {
                Some((f, v)) => (f.to_ascii_lowercase(), Some(v.to_owned())),
                None => (arg.to_ascii_lowercase(), None),
            };
            let mut value = |name: &str| -> Result<String, String> {
                inline
                    .clone()
                    .or_else(|| args.next())
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| format!("option {name} requires a value"))
            };
            match flag.as_str() {
                "--uninstall" | "/uninstall" | "--remove" => out.mode = Mode::Uninstall,
                "--silent" | "/s" | "/silent" | "--quiet" => out.display = Display::Silent,
                "--passive" | "/p" | "/passive" => {
                    // Silent wins over passive mode, whatever the order.
                    if out.display != Display::Silent {
                        out.display = Display::Passive;
                    }
                    out.launch = true;
                }
                "--launch" => out.launch = true,
                "--purge" => out.purge = true,
                "--dir" | "/d" => out.dir = Some(PathBuf::from(value("--dir")?)),
                "--lang" => out.lang = Some(value("--lang")?),
                "--step" => {
                    let name = value("--step")?;
                    out.step = Some(
                        Step::from_name(&name)
                            .ok_or_else(|| format!("unknown screen: \"{name}\""))?,
                    );
                }
                _ => return Err(format!("unknown argument: \"{arg}\"")),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(list: &[&str]) -> Result<Args, String> {
        Args::parse(list.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn step_names_round_trip() {
        for step in Step::ALL {
            assert_eq!(Step::from_name(step.name()), Some(step));
        }
        assert_eq!(Step::from_name("whatever"), None);
        assert_eq!(Step::from_name("Welcome"), None, "names are lowercase");
    }

    #[test]
    fn install_rail_follows_the_flow() {
        let rail = |s: Step| s.rail_index(Mode::Install);
        assert_eq!(
            [Step::Welcome, Step::Options, Step::Progress, Step::Done].map(rail),
            [0, 1, 2, 3]
        );
        // The error stays on the step that failed.
        assert_eq!(rail(Step::Error), rail(Step::Progress));
    }

    #[test]
    fn uninstall_rail_has_three_steps_and_no_options() {
        let rail = |s: Step| s.rail_index(Mode::Uninstall);
        assert_eq!([Step::Welcome, Step::Progress, Step::Done].map(rail), [0, 1, 2]);
        assert_eq!(rail(Step::Error), rail(Step::Progress));
        assert_eq!(rail(Step::Options), 0);
    }

    #[test]
    fn every_rail_index_exists() {
        for mode in [Mode::Install, Mode::Uninstall] {
            for step in Step::ALL {
                assert!(step.rail_index(mode) < rail_len(mode), "{mode:?} {step:?}");
            }
        }
        // The last screen of the flow is indeed the last rail step.
        assert_eq!(Step::Done.rail_index(Mode::Install), rail_len(Mode::Install) - 1);
        assert_eq!(Step::Done.rail_index(Mode::Uninstall), rail_len(Mode::Uninstall) - 1);
    }

    #[test]
    fn transitions_go_forward_or_back() {
        use Direction::{Back, Forward};
        assert_eq!(Direction::between(Step::Welcome, Step::Options), Forward);
        assert_eq!(Direction::between(Step::Options, Step::Progress), Forward);
        assert_eq!(Direction::between(Step::Progress, Step::Done), Forward);
        assert_eq!(Direction::between(Step::Progress, Step::Error), Forward);
        assert_eq!(Direction::between(Step::Options, Step::Welcome), Back);
        // Cancellation returns to the welcome screen.
        assert_eq!(Direction::between(Step::Progress, Step::Welcome), Back);
        // From the error: "Change folder" goes back, "Retry" goes forward.
        assert_eq!(Direction::between(Step::Error, Step::Options), Back);
        assert_eq!(Direction::between(Step::Error, Step::Progress), Forward);
        assert_eq!(Direction::between(Step::Done, Step::Welcome), Back);
        assert_eq!(Direction::Forward.sign(), 1.0);
        assert_eq!(Direction::Back.sign(), -1.0);
    }

    #[test]
    fn classifies_what_is_already_installed() {
        assert_eq!(Kind::classify(None, "0.4.0"), Kind::Fresh);
        assert_eq!(Kind::classify(Some("0.3.9"), "0.4.0"), Kind::Update);
        assert_eq!(Kind::classify(Some("0.4.0"), "0.4.0"), Kind::Reinstall);
        assert_eq!(Kind::classify(Some("0.5.0"), "0.4.0"), Kind::Downgrade);
    }

    #[test]
    fn classification_understands_channels() {
        // A beta is older than the corresponding final version.
        assert_eq!(Kind::classify(Some("0.4.0-beta.2"), "0.4.0"), Kind::Update);
        assert_eq!(Kind::classify(Some("0.4.0"), "0.4.0-beta.2"), Kind::Downgrade);
        assert_eq!(Kind::classify(Some("0.4.0-beta.1"), "0.4.0-beta.2"), Kind::Update);
        assert_eq!(Kind::classify(Some("0.4.0-rc.1"), "0.4.0-beta.9"), Kind::Downgrade);
        assert_eq!(Kind::classify(Some("0.4.0-alpha.3"), "0.4.0-beta.1"), Kind::Update);
        assert_eq!(Kind::classify(Some("v0.4.0"), "0.4.0+build7"), Kind::Reinstall);
    }

    #[test]
    fn unreadable_versions_count_as_fresh() {
        assert_eq!(Kind::classify(Some("anything at all"), "0.4.0"), Kind::Fresh);
        assert_eq!(Kind::classify(Some(""), "0.4.0"), Kind::Fresh);
        assert_eq!(Kind::classify(Some("0.4.0"), "?"), Kind::Fresh);
    }

    #[test]
    fn kinds_map_to_distinct_texts() {
        let kinds = [Kind::Fresh, Kind::Update, Kind::Reinstall, Kind::Downgrade];
        let suffixes: std::collections::BTreeSet<_> = kinds.iter().map(|k| k.suffix()).collect();
        let buttons: std::collections::BTreeSet<_> = kinds.iter().map(|k| k.button_key()).collect();
        assert_eq!(suffixes.len(), kinds.len());
        assert_eq!(buttons.len(), kinds.len());
    }

    #[test]
    fn no_arguments_means_a_normal_install() {
        assert_eq!(parse(&[]), Ok(Args::default()));
        let args = Args::default();
        assert_eq!(args.mode, Mode::Install);
        assert_eq!(args.display, Display::Full);
        assert!(!args.launch);
    }

    #[test]
    fn passive_is_what_the_updater_sends() {
        // `mixtape` runs `setup /P` to update itself, then quits.
        let args = parse(&["/P"]).unwrap();
        assert_eq!(args.display, Display::Passive);
        assert!(args.launch, "the application must restart after its update");
        assert_eq!(parse(&["--passive"]), parse(&["/p"]));
    }

    #[test]
    fn silent_wins_over_passive_in_any_order() {
        assert_eq!(parse(&["/S"]).unwrap().display, Display::Silent);
        assert_eq!(parse(&["--silent", "/P"]).unwrap().display, Display::Silent);
        assert_eq!(parse(&["/P", "--silent"]).unwrap().display, Display::Silent);
    }

    #[test]
    fn reads_uninstall_and_launch() {
        let args = parse(&["--uninstall"]).unwrap();
        assert_eq!(args.mode, Mode::Uninstall);
        assert_eq!(parse(&["/uninstall"]).unwrap().mode, Mode::Uninstall);
        assert!(parse(&["--launch"]).unwrap().launch);
    }

    #[test]
    fn purge_is_opt_in() {
        assert!(!parse(&["--uninstall"]).unwrap().purge);
        assert!(parse(&["--uninstall", "--purge"]).unwrap().purge);
    }

    #[test]
    fn reads_values_in_both_forms() {
        assert_eq!(
            parse(&["--dir", r"D:\Musique\mixtape"]).unwrap().dir,
            Some(PathBuf::from(r"D:\Musique\mixtape"))
        );
        assert_eq!(
            parse(&[r"--dir=D:\a b\mixtape"]).unwrap().dir,
            Some(PathBuf::from(r"D:\a b\mixtape"))
        );
        assert_eq!(parse(&[r"/D=E:\x"]).unwrap().dir, Some(PathBuf::from(r"E:\x")));
        assert_eq!(parse(&["--lang", "ru"]).unwrap().lang.as_deref(), Some("ru"));
        assert_eq!(parse(&["--lang=pt"]).unwrap().lang.as_deref(), Some("pt"));
        assert_eq!(parse(&["--step", "options"]).unwrap().step, Some(Step::Options));
    }

    #[test]
    fn rejects_bad_input_instead_of_guessing() {
        assert!(parse(&["--dir"]).unwrap_err().contains("--dir"));
        assert!(parse(&["--dir="]).is_err());
        assert!(parse(&["--lang"]).is_err());
        assert!(parse(&["--step", "nonexistent"]).unwrap_err().contains("nonexistent"));
        assert!(parse(&["--step"]).is_err());
        assert!(parse(&["--whatever"]).unwrap_err().contains("--whatever"));
        assert!(parse(&["file.txt"]).is_err());
    }

    #[test]
    fn options_are_case_insensitive() {
        assert_eq!(parse(&["--SILENT"]).unwrap().display, Display::Silent);
        assert_eq!(parse(&["/Uninstall"]).unwrap().mode, Mode::Uninstall);
        // The value keeps its case.
        assert_eq!(
            parse(&["--DIR=C:\\Mixed\\Case"]).unwrap().dir,
            Some(PathBuf::from("C:\\Mixed\\Case"))
        );
    }

    #[test]
    fn combines_several_options() {
        let args = parse(&["--uninstall", "--silent", "--lang", "es"]).unwrap();
        assert_eq!(args.mode, Mode::Uninstall);
        assert_eq!(args.display, Display::Silent);
        assert_eq!(args.lang.as_deref(), Some("es"));
    }
}
