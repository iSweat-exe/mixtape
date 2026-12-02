//! Parcours de l'installeur, sans rien de graphique : écrans, sens des
//! transitions, étape du rail, nature de l'installation (nouvelle, mise à jour…)
//! et arguments de la ligne de commande. L'interface (`ui`) ne fait que le
//! dessiner ; tout ce qui peut mal tourner se teste ici.

use std::path::PathBuf;

use mixtape_core::version::Version;

/// Ce que fait cette exécution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Install,
    Uninstall,
}

/// Écrans de l'installeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Bienvenue (installation) ou confirmation (désinstallation).
    Welcome,
    Options,
    Progress,
    Done,
    Error,
}

impl Step {
    pub const ALL: [Step; 5] =
        [Step::Welcome, Step::Options, Step::Progress, Step::Done, Step::Error];

    /// Nom utilisé par `--step` (développement : ouvrir directement un écran).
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

    /// Rang dans le parcours : sert à décider du sens d'une transition.
    const fn order(self) -> u8 {
        match self {
            Self::Welcome => 0,
            Self::Options => 1,
            Self::Progress => 2,
            Self::Error => 3,
            Self::Done => 4,
        }
    }

    /// Étape du rail latéral que cet écran illumine. L'erreur reste sur
    /// l'étape qui a échoué ; la désinstallation n'a pas d'écran d'options.
    pub const fn rail_index(
        self,
        mode: Mode,
    ) -> usize {
        match (mode, self) {
            (_, Self::Welcome) => 0,
            (Mode::Install, Self::Options) => 1,
            (Mode::Install, Self::Progress | Self::Error) => 2,
            (Mode::Install, Self::Done) => 3,
            // Pas d'options en désinstallation : si jamais on y est, on reste sur la confirmation.
            (Mode::Uninstall, Self::Options) => 0,
            (Mode::Uninstall, Self::Progress | Self::Error) => 1,
            (Mode::Uninstall, Self::Done) => 2,
        }
    }
}

/// Nombre d'étapes du rail.
pub const fn rail_len(mode: Mode) -> usize {
    match mode {
        Mode::Install => 4,
        Mode::Uninstall => 3,
    }
}

/// Sens d'une transition : le nouvel écran arrive de la droite (avancer) ou de
/// la gauche (revenir).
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
        // « Réessayer » relance la progression : c'est avancer, même depuis l'erreur.
        if to == Step::Progress || to.order() > from.order() { Self::Forward } else { Self::Back }
    }

    /// `+1` pour avancer, `-1` pour revenir : multiplicateur des décalages.
    pub const fn sign(self) -> f32 {
        match self {
            Self::Forward => 1.0,
            Self::Back => -1.0,
        }
    }
}

/// Nature de l'installation selon ce qui est déjà présent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fresh,
    Update,
    Reinstall,
    Downgrade,
}

impl Kind {
    /// `installed` : version trouvée sur la machine ; `bundled` : celle de l'installeur.
    /// Une version illisible est traitée comme une installation neuve (on ne
    /// prétend pas comparer ce qu'on ne comprend pas).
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

    /// Suffixe des clés de traduction (`welcome-title-<suffixe>`), vide pour une
    /// installation neuve.
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Fresh => "",
            Self::Update => "-update",
            Self::Reinstall => "-reinstall",
            Self::Downgrade => "-downgrade",
        }
    }

    /// Clé du bouton principal de l'écran d'accueil.
    pub const fn button_key(self) -> &'static str {
        match self {
            Self::Fresh => "btn-install",
            Self::Update => "btn-update",
            Self::Reinstall => "btn-reinstall",
            Self::Downgrade => "btn-downgrade",
        }
    }
}

/// Façon de se présenter à l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// Fenêtre complète, avec les questions.
    Full,
    /// `/P` : fenêtre avec la barre de progression, sans question ; relance l'application ensuite.
    Passive,
    /// `/S` : aucune fenêtre.
    Silent,
}

/// Arguments de la ligne de commande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    pub display: Display,
    /// Dossier imposé (`--dir`, `/D=`).
    pub dir: Option<PathBuf>,
    /// Langue imposée (`--lang fr-FR`).
    pub lang: Option<String>,
    /// Écran à ouvrir directement (développement).
    pub step: Option<Step>,
    /// Lancer l'application une fois l'installation terminée.
    pub launch: bool,
    /// Désinstallation : retirer aussi les données de l'utilisateur (`--purge`).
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
    /// Lit les arguments (sans le nom du programme). Les options existent en
    /// `--option` et, pour celles des installeurs Windows classiques, en `/O`.
    pub fn parse<I>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut out = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            // `--nom=valeur` et `/D=valeur`.
            let (flag, inline) = match arg.split_once('=') {
                Some((f, v)) => (f.to_ascii_lowercase(), Some(v.to_owned())),
                None => (arg.to_ascii_lowercase(), None),
            };
            let mut value = |name: &str| -> Result<String, String> {
                inline
                    .clone()
                    .or_else(|| args.next())
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| format!("l'option {name} attend une valeur"))
            };
            match flag.as_str() {
                "--uninstall" | "/uninstall" | "--remove" => out.mode = Mode::Uninstall,
                "--silent" | "/s" | "/silent" | "--quiet" => out.display = Display::Silent,
                "--passive" | "/p" | "/passive" => {
                    // Le silence l'emporte sur le mode passif, quel que soit l'ordre.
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
                            .ok_or_else(|| format!("écran inconnu : « {name} »"))?,
                    );
                }
                _ => return Err(format!("argument inconnu : « {arg} »")),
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
        assert_eq!(Step::from_name("nimporte"), None);
        assert_eq!(Step::from_name("Welcome"), None, "les noms sont en minuscules");
    }

    #[test]
    fn install_rail_follows_the_flow() {
        let rail = |s: Step| s.rail_index(Mode::Install);
        assert_eq!(
            [Step::Welcome, Step::Options, Step::Progress, Step::Done].map(rail),
            [0, 1, 2, 3]
        );
        // L'erreur reste sur l'étape qui a échoué.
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
        // Le dernier écran du parcours est bien la dernière étape du rail.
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
        // L'annulation renvoie à l'accueil.
        assert_eq!(Direction::between(Step::Progress, Step::Welcome), Back);
        // Depuis l'erreur : « Changer de dossier » recule, « Réessayer » avance.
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
        // Une bêta est antérieure à la version finale correspondante.
        assert_eq!(Kind::classify(Some("0.4.0-beta.2"), "0.4.0"), Kind::Update);
        assert_eq!(Kind::classify(Some("0.4.0"), "0.4.0-beta.2"), Kind::Downgrade);
        assert_eq!(Kind::classify(Some("0.4.0-beta.1"), "0.4.0-beta.2"), Kind::Update);
        assert_eq!(Kind::classify(Some("0.4.0-rc.1"), "0.4.0-beta.9"), Kind::Downgrade);
        assert_eq!(Kind::classify(Some("0.4.0-alpha.3"), "0.4.0-beta.1"), Kind::Update);
        assert_eq!(Kind::classify(Some("v0.4.0"), "0.4.0+build7"), Kind::Reinstall);
    }

    #[test]
    fn unreadable_versions_count_as_fresh() {
        assert_eq!(Kind::classify(Some("n'importe quoi"), "0.4.0"), Kind::Fresh);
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
        // `mixtape` lance `setup /P` pour se mettre à jour, puis quitte.
        let args = parse(&["/P"]).unwrap();
        assert_eq!(args.display, Display::Passive);
        assert!(args.launch, "l'application doit repartir après sa mise à jour");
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
        assert!(parse(&["--step", "inconnu"]).unwrap_err().contains("inconnu"));
        assert!(parse(&["--step"]).is_err());
        assert!(parse(&["--nimporte-quoi"]).unwrap_err().contains("--nimporte-quoi"));
        assert!(parse(&["fichier.txt"]).is_err());
    }

    #[test]
    fn options_are_case_insensitive() {
        assert_eq!(parse(&["--SILENT"]).unwrap().display, Display::Silent);
        assert_eq!(parse(&["/Uninstall"]).unwrap().mode, Mode::Uninstall);
        // La valeur, elle, garde sa casse.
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
