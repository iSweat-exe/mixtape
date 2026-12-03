//! SemVer versions and release channels (`-dev`, `-alpha`, `-beta`, `-rc`).
//!
//! Shared by the app (update check), the installer (install, update, reinstall) and the
//! release feed generator: a single definition of "newer".
//!
//! The order follows SemVer 2.0 (`1.0.0-beta.2 < 1.0.0-beta.11 < 1.0.0-rc.1 < 1.0.0`,
//! build metadata `+…` ignored), with one difference: channels are ranked by maturity,
//! `dev < alpha < beta < rc < stable`, whereas SemVer's alphabetical order would place
//! `dev` between `beta` and `rc`.

use std::cmp::Ordering;
use std::fmt;

/// Release channel, from least to most stable.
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

    /// Channel name in the feed and in version numbers.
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

    /// Does a subscriber to this channel receive releases from `release`? Each channel
    /// also receives the more stable ones: `beta` receives `beta`, `rc` and `stable`.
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

/// Pre-release identifier: numeric or alphanumeric.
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
            // SemVer: a numeric identifier precedes an alphanumeric one.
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

/// Version `major.minor.patch[-pre-release]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pre: Vec<Ident>,
}

impl Version {
    /// Parses a version. Lenient: `v` prefix, missing numbers (`1.2` = `1.2.0`), `+…`
    /// metadata ignored. `None` if the text is not a version.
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
                    // The channel name is case-insensitive (`RC.1`).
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

    /// Channel of this version: that of its first pre-release identifier (`-beta.2` and
    /// `-beta2`: `beta`). A pre-release with an unknown name (`-nightly`) is filed under
    /// `dev`, the least stable channel.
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

    /// Pre-release number (`-beta.2`: 2), if any.
    pub fn pre_number(&self) -> Option<u64> {
        self.pre.iter().skip(1).find_map(|i| match i {
            Ident::Num(n) => Some(*n),
            Ident::Text(_) => None,
        })
    }

    /// Same version without pre-release (`1.0.0-rc.1`: `1.0.0`).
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
                // A pre-release precedes the final version with the same numbers.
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

/// Is `a` strictly newer than `b`? False if either is not a version.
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
        Version::parse(s).unwrap_or_else(|| panic!("invalid version: {s}"))
    }

    #[test]
    fn follows_the_semver_precedence_example() {
        // Example from the SemVer 2.0 specification, with our channels.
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
            assert!(v(pair[0]) < v(pair[1]), "{} must precede {}", pair[0], pair[1]);
        }
    }

    #[test]
    fn channels_rank_by_maturity() {
        // `dev` is the least stable, even though "dev" > "beta" alphabetically.
        assert!(v("1.0.0-dev.9") < v("1.0.0-alpha.1"));
        assert!(v("1.0.0-alpha.4") < v("1.0.0-beta.1"));
        assert!(v("1.0.0-beta.9") < v("1.0.0-rc.1"));
        // A higher version number always wins over the channel.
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
        assert!(!is_newer("nonsense", "1.0.0"));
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
