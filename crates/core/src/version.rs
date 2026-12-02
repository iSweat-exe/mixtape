//! Versions SemVer et canaux de publication (`-dev`, `-alpha`, `-beta`, `-rc`).
//!
//! Partagé par l'application (vérification des mises à jour), l'installeur
//! (installer, mettre à jour, réinstaller) et le générateur du flux de versions :
//! une seule définition de « plus récent ».
//!
//! L'ordre suit SemVer 2.0 (`1.0.0-beta.2 < 1.0.0-beta.11 < 1.0.0-rc.1 < 1.0.0`,
//! métadonnées de compilation `+…` ignorées), avec une précision : les canaux
//! se classent par maturité — `dev < alpha < beta < rc < stable` — là où l'ordre
//! alphabétique de SemVer placerait `dev` entre `beta` et `rc`.

use std::cmp::Ordering;
use std::fmt;

/// Canal de publication, du moins stable au plus stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Channel {
    Dev,
    Alpha,
    Beta,
    Rc,
    #[default]
    Stable,
}

impl Channel {
    pub const ALL: [Channel; 5] =
        [Channel::Dev, Channel::Alpha, Channel::Beta, Channel::Rc, Channel::Stable];

    /// Nom du canal dans le flux et dans les numéros de version.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Alpha => "alpha",
            Self::Beta => "beta",
            Self::Rc => "rc",
            Self::Stable => "stable",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|c| c.label() == name)
    }

    /// Un abonné à ce canal reçoit-il les publications de `release` ? Chaque canal
    /// reçoit aussi les plus stables : `beta` reçoit `beta`, `rc` et `stable`.
    pub fn accepts(
        self,
        release: Channel,
    ) -> bool {
        release >= self
    }
}

impl fmt::Display for Channel {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Identifiant de préversion : numérique ou alphanumérique.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Ident {
    Num(u64),
    Text(String),
}

impl Ord for Ident {
    fn cmp(
        &self,
        other: &Self,
    ) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            // SemVer : un identifiant numérique précède un identifiant alphanumérique.
            (Self::Num(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Num(_)) => Ordering::Greater,
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Ident {
    fn partial_cmp(
        &self,
        other: &Self,
    ) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Version `majeur.mineur.correctif[-préversion]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pre: Vec<Ident>,
}

impl Version {
    /// Lit une version. Indulgent : préfixe `v`, numéros manquants (`1.2` = `1.2.0`),
    /// métadonnées `+…` ignorées. `None` si le texte n'est pas une version.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let mut numbers = [0u64; 3];
        for (count, part) in core.split('.').enumerate() {
            if count == 3 || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            numbers[count] = part.parse().ok()?;
        }
        let mut idents = Vec::new();
        if let Some(pre) = pre {
            for (i, part) in pre.split('.').enumerate() {
                let valid = !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
                if !valid {
                    return None;
                }
                idents.push(if part.bytes().all(|b| b.is_ascii_digit()) {
                    Ident::Num(part.parse().ok()?)
                } else if i == 0 {
                    // Le canal s'écrit sans tenir compte de la casse (`RC.1`).
                    Ident::Text(part.to_ascii_lowercase())
                } else {
                    Ident::Text(part.to_owned())
                });
            }
        }
        Some(Self {
            major: numbers[0],
            minor: numbers[1],
            patch: numbers[2],
            pre: idents,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    /// Canal de cette version : celui de son premier identifiant de préversion
    /// (`-beta.2` et `-beta2` : `beta`). Une préversion au nom inconnu
    /// (`-nightly`) est rangée dans `dev`, le canal le moins stable.
    pub fn channel(&self) -> Channel {
        let Some(first) = self.pre.first() else {
            return Channel::Stable;
        };
        let Ident::Text(text) = first else {
            return Channel::Dev;
        };
        let label = text.trim_end_matches(|c: char| c.is_ascii_digit());
        match Channel::parse(label) {
            Some(Channel::Stable) | None => Channel::Dev,
            Some(channel) => channel,
        }
    }

    /// Numéro de préversion (`-beta.2` : 2), s'il y en a un.
    pub fn pre_number(&self) -> Option<u64> {
        self.pre.iter().skip(1).find_map(|i| match i {
            Ident::Num(n) => Some(*n),
            Ident::Text(_) => None,
        })
    }

    /// Même version sans préversion (`1.0.0-rc.1` : `1.0.0`).
    pub fn release(&self) -> Self {
        Self { pre: Vec::new(), ..self.clone() }
    }
}

impl Ord for Version {
    fn cmp(
        &self,
        other: &Self,
    ) -> Ordering {
        let core = |v: &Self| (v.major, v.minor, v.patch);
        core(self).cmp(&core(other)).then_with(|| {
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // Une préversion précède la version finale du même numéro.
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    self.channel().cmp(&other.channel()).then_with(|| self.pre.cmp(&other.pre))
                }
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(
        &self,
        other: &Self,
    ) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        for (i, ident) in self.pre.iter().enumerate() {
            f.write_str(if i == 0 { "-" } else { "." })?;
            match ident {
                Ident::Num(n) => write!(f, "{n}")?,
                Ident::Text(t) => f.write_str(t)?,
            }
        }
        Ok(())
    }
}

/// `a` est-elle strictement plus récente que `b` ? Faux si l'une n'est pas une version.
pub fn is_newer(
    a: &str,
    b: &str,
) -> bool {
    matches!((Version::parse(a), Version::parse(b)), (Some(a), Some(b)) if a > b)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap_or_else(|| panic!("version invalide : {s}"))
    }

    #[test]
    fn follows_the_semver_precedence_example() {
        // Exemple de la spécification SemVer 2.0, avec nos canaux.
        let ordered = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
        ];
        for pair in ordered.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{} doit précéder {}", pair[0], pair[1]);
        }
    }

    #[test]
    fn channels_rank_by_maturity() {
        // `dev` est le moins stable, même si « dev » > « beta » alphabétiquement.
        assert!(v("1.0.0-dev.9") < v("1.0.0-alpha.1"));
        assert!(v("1.0.0-alpha.4") < v("1.0.0-beta.1"));
        assert!(v("1.0.0-beta.9") < v("1.0.0-rc.1"));
        // Un numéro de version supérieur l'emporte toujours sur le canal.
        assert!(v("1.1.0-dev.1") > v("1.0.0"));
    }

    #[test]
    fn detects_the_channel() {
        assert_eq!(v("0.4.0").channel(), Channel::Stable);
        assert_eq!(v("0.4.0-dev").channel(), Channel::Dev);
        assert_eq!(v("0.4.0-alpha.3").channel(), Channel::Alpha);
        assert_eq!(v("0.4.0-beta2").channel(), Channel::Beta);
        assert_eq!(v("0.4.0-RC.1").channel(), Channel::Rc);
        assert_eq!(v("0.4.0-nightly.20261201").channel(), Channel::Dev);
        assert_eq!(v("0.4.0-beta.7").pre_number(), Some(7));
    }

    #[test]
    fn parses_leniently_and_ignores_build_metadata() {
        assert_eq!(v("v1.2"), v("1.2.0"));
        assert_eq!(v("1.2.0+build7"), v("1.2.0"));
        assert_eq!(v("1.2.0-rc.1+sha.abc").to_string(), "1.2.0-rc.1");
        assert!(Version::parse("").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("1.x.0").is_none());
        assert!(Version::parse("1.0.0-").is_none());
        assert!(Version::parse("1.0.0-beta..1").is_none());
        assert!(Version::parse("99999999999999999999.0.0").is_none());
    }

    #[test]
    fn newer_matches_the_updater_expectations() {
        assert!(is_newer("0.4.0", "0.3.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.4.0-beta", "0.4.0"));
        assert!(is_newer("0.4.0", "0.4.0-beta"));
        assert!(is_newer("0.4.0-beta.2", "0.4.0-beta.1"));
        assert!(!is_newer("1.2.0", "1.2"));
        assert!(!is_newer("1.2.0+build7", "1.2.0"));
        assert!(!is_newer("n'importe quoi", "1.0.0"));
    }

    #[test]
    fn channels_receive_the_more_stable_ones() {
        assert!(Channel::Beta.accepts(Channel::Beta));
        assert!(Channel::Beta.accepts(Channel::Rc));
        assert!(Channel::Beta.accepts(Channel::Stable));
        assert!(!Channel::Beta.accepts(Channel::Alpha));
        assert!(!Channel::Stable.accepts(Channel::Rc));
        assert!(Channel::Dev.accepts(Channel::Dev));
        assert_eq!(Channel::parse(" Beta "), Some(Channel::Beta));
        assert_eq!(Channel::parse("nightly"), None);
    }

    #[test]
    fn display_round_trips() {
        for text in ["0.1.0", "1.0.0-rc.1", "2.3.4-alpha.beta.7"] {
            assert_eq!(v(text).to_string(), text);
        }
    }
}
