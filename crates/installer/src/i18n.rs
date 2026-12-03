//! Installer texts: French, English, Portuguese, Spanish, Russian.
//!
//! The Fluent files are in `locales/installer/`; they rely on `mixtape-i18n` (language
//! negotiation, formatting) like the application does. To add a language: copy `en.ftl`,
//! translate it, and add a line to [`LANGUAGES`]. Tests reject a missing key or a
//! forgotten variable.

use mixtape_i18n::{FluentArgs, LanguageIdentifier, Localizer, Pseudo};

/// A shipped language: identifier and Fluent content.
#[derive(Debug, Clone, Copy)]
pub struct Language {
    pub id: &'static str,
    pub source: &'static str,
}

/// Installer languages. The first one is the reference language and the fallback.
pub const LANGUAGES: [Language; 5] = [
    Language {
        id: "en",
        source: include_str!("../../../locales/installer/en.ftl"),
    },
    Language {
        id: "fr-FR",
        source: include_str!("../../../locales/installer/fr-FR.ftl"),
    },
    Language {
        id: "pt",
        source: include_str!("../../../locales/installer/pt.ftl"),
    },
    Language {
        id: "es",
        source: include_str!("../../../locales/installer/es.ftl"),
    },
    Language {
        id: "ru",
        source: include_str!("../../../locales/installer/ru.ftl"),
    },
];

fn sources() -> Vec<(&'static str, &'static str)> {
    LANGUAGES.iter().map(|l| (l.id, l.source)).collect()
}

/// Texts in a given language.
#[derive(Debug)]
pub struct Texts {
    localizer: Localizer,
    id: &'static str,
}

impl Texts {
    #[allow(clippy::panic)]
    /// Closest language to the `requested` preferences (`pt-BR` gives `pt`, `fr-CA` gives
    /// `fr-FR`); English if none matches.
    pub fn new(requested: &[LanguageIdentifier]) -> Self {
        let localizer = match Localizer::from_sources(&sources(), requested, Pseudo::Off) {
            Ok(localizer) => localizer,
            // Covered by the tests: only happens if a shipped file is broken.
            Err(e) => panic!("invalid installer translations: {e}"),
        };
        let first = localizer.languages().first().map(ToString::to_string);
        let id = LANGUAGES
            .iter()
            .find(|l| first.as_deref() == Some(l.id))
            .map_or(LANGUAGES[0].id, |l| l.id);
        Self { localizer, id }
    }

    /// System language.
    pub fn system() -> Self {
        Self::new(&mixtape_i18n::system_languages())
    }

    /// Language identified by `id` (one of the [`LANGUAGES`]).
    pub fn for_id(id: &str) -> Self {
        let requested: Vec<LanguageIdentifier> = id.parse().into_iter().collect();
        Self::new(&requested)
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Name of this language, in that language (e.g. "Français").
    pub fn language_name(&self) -> String {
        self.t("language-name")
    }

    pub fn t(
        &self,
        key: &str,
    ) -> String {
        self.localizer.format(key, None)
    }

    /// Size in bytes, with the language's units and decimal separator.
    pub fn size(
        &self,
        bytes: u64,
    ) -> String {
        let (kb, mb, gb) = (self.t("unit-kb"), self.t("unit-mb"), self.t("unit-gb"));
        let decimal = self.t("unit-decimal").chars().next().unwrap_or('.');
        crate::paths::format_size_with(
            bytes,
            &crate::paths::SizeStyle { kb: &kb, mb: &mb, gb: &gb, decimal },
        )
    }

    /// Translates with variables (`{ $name }`), all passed as text.
    pub fn tr(
        &self,
        key: &str,
        args: &[(&str, &str)],
    ) -> String {
        let mut fluent = FluentArgs::new();
        for (name, value) in args {
            fluent.set(*name, *value);
        }
        self.localizer.format(key, Some(&fluent))
    }
}

/// Language names in their own language, for the selector: `(id, name)`.
pub fn language_names() -> Vec<(&'static str, String)> {
    LANGUAGES.iter().map(|l| (l.id, Texts::for_id(l.id).language_name())).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::engine::{FailureKind, INSTALL_TASK_COUNT, UNINSTALL_TASK_COUNT};
    use crate::paths::DirIssue;
    use mixtape_core::version::Channel;

    /// `key → variables` of a Fluent file.
    fn messages(source: &str) -> BTreeMap<String, BTreeSet<String>> {
        let mut out = BTreeMap::new();
        for line in source.lines() {
            let Some((key, value)) = line.split_once(" = ") else { continue };
            if line.starts_with('#') || key.contains(' ') {
                continue;
            }
            let mut vars = BTreeSet::new();
            let mut rest = value;
            while let Some(i) = rest.find('$') {
                let name: String = rest[i + 1..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                    .collect();
                rest = &rest[i + 1 + name.len()..];
                vars.insert(name);
            }
            assert!(out.insert(key.to_owned(), vars).is_none(), "duplicate key: {key}");
        }
        out
    }

    fn english() -> BTreeMap<String, BTreeSet<String>> {
        messages(LANGUAGES[0].source)
    }

    #[test]
    fn every_language_parses() {
        for language in LANGUAGES {
            Localizer::from_sources(&[(language.id, language.source)], &[], Pseudo::Off)
                .unwrap_or_else(|e| panic!("{}: {e}", language.id));
        }
    }

    #[test]
    fn every_language_defines_exactly_the_same_keys() {
        let reference = english();
        assert!(reference.len() > 100, "the reference file seems empty");
        for language in &LANGUAGES[1..] {
            let other = messages(language.source);
            let missing: Vec<_> = reference.keys().filter(|k| !other.contains_key(*k)).collect();
            let extra: Vec<_> = other.keys().filter(|k| !reference.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{}: missing keys {missing:?}", language.id);
            assert!(extra.is_empty(), "{}: unexpected keys {extra:?}", language.id);
        }
    }

    #[test]
    fn every_language_keeps_the_same_variables() {
        let reference = english();
        for language in &LANGUAGES[1..] {
            for (key, vars) in messages(language.source) {
                assert_eq!(
                    Some(&vars),
                    reference.get(&key),
                    "{}: different variables for \"{key}\"",
                    language.id
                );
            }
        }
    }

    #[test]
    fn no_translation_is_empty_or_left_in_english() {
        for language in &LANGUAGES[1..] {
            let texts = Texts::for_id(language.id);
            assert_eq!(texts.id(), language.id);
            for key in english().keys() {
                let value = texts.t(key);
                assert!(!value.trim().is_empty(), "{}: \"{key}\" is empty", language.id);
                assert_ne!(&value, key, "{}: \"{key}\" not found", language.id);
            }
            // A long text identical to the English one is a forgotten translation.
            let en = Texts::for_id("en");
            for key in ["welcome-body", "done-body", "keep-warning", "error-message-other"] {
                assert_ne!(texts.t(key), en.t(key), "{}: \"{key}\" not translated", language.id);
            }
        }
    }

    #[test]
    fn engine_concepts_all_have_a_text() {
        let keys = english();
        let mut needed: Vec<String> = Vec::new();
        for kind in [
            FailureKind::AccessDenied,
            FailureKind::InUse,
            FailureKind::DiskFull,
            FailureKind::Signature,
            FailureKind::Payload,
            FailureKind::Registry,
            FailureKind::BadFolder,
            FailureKind::NotInstalled,
            FailureKind::Other,
        ] {
            needed.push(format!("error-message-{}", kind.key()));
            needed.push(format!("error-detail-{}", kind.key()));
        }
        needed.extend((0..INSTALL_TASK_COUNT).map(|i| format!("task-install-{i}")));
        needed.extend((0..UNINSTALL_TASK_COUNT).map(|i| format!("task-uninstall-{i}")));
        needed.extend((0..4).map(|i| format!("rail-install-{i}")));
        needed.extend((0..3).map(|i| format!("rail-uninstall-{i}")));
        for channel in Channel::ALL {
            if channel != Channel::Stable {
                needed.push(format!("channel-{}", channel.label()));
            }
        }
        for issue in DirIssue::ALL {
            needed.push(format!("folder-issue-{}", issue.key()));
        }
        for key in needed {
            assert!(keys.contains_key(&key), "key \"{key}\" missing from the texts");
        }
    }

    #[test]
    fn negotiates_regional_variants() {
        let id = |tag: &str| Texts::new(&[tag.parse().unwrap()]).id();
        assert_eq!(id("pt-BR"), "pt");
        assert_eq!(id("pt-PT"), "pt");
        assert_eq!(id("es-MX"), "es");
        assert_eq!(id("es-ES"), "es");
        assert_eq!(id("ru-RU"), "ru");
        assert_eq!(id("fr-CA"), "fr-FR");
        assert_eq!(id("fr"), "fr-FR");
        assert_eq!(id("en-GB"), "en");
    }

    #[test]
    fn unknown_languages_fall_back_to_english() {
        assert_eq!(Texts::new(&["ja".parse().unwrap()]).id(), "en");
        assert_eq!(Texts::new(&[]).id(), "en");
        assert_eq!(Texts::for_id("klingon-ish").id(), "en");
    }

    #[test]
    fn the_first_supported_preference_wins() {
        let requested = ["ja".parse().unwrap(), "ru".parse().unwrap(), "fr".parse().unwrap()];
        assert_eq!(Texts::new(&requested).id(), "ru");
    }

    #[test]
    fn variables_are_substituted() {
        // Expected values are French/Portuguese/Russian output from the shipped locales.
        let fr = Texts::for_id("fr-FR");
        assert_eq!(fr.tr("time-seconds", &[("n", "15")]), "environ 15 s");
        let ru = Texts::for_id("ru");
        assert_eq!(ru.tr("time-minutes", &[("n", "2")]), "около 2 мин");
        let es = Texts::for_id("es");
        assert!(
            es.tr("options-space", &[("size", "42 MB"), ("free", "118 GB"), ("volume", "C:")])
                .contains("118 GB")
        );
        assert_eq!(
            Texts::for_id("pt").tr("error-code", &[("code", "INS-0005")]),
            "código INS-0005"
        );
    }

    #[test]
    fn sizes_use_each_language_units_and_separator() {
        const MIB: u64 = 1024 * 1024;
        let size = (38.1 * MIB as f64) as u64;
        assert_eq!(Texts::for_id("en").size(size), "38.1 MB");
        assert_eq!(Texts::for_id("fr-FR").size(size), "38,1 Mo");
        assert_eq!(Texts::for_id("pt").size(size), "38,1 MB");
        assert_eq!(Texts::for_id("es").size(size), "38,1 MB");
        assert_eq!(Texts::for_id("ru").size(size), "38,1 МБ");
        assert_eq!(Texts::for_id("fr-FR").size(118 * 1024 * MIB), "118 Go");
    }

    #[test]
    fn language_names_are_native() {
        let names = language_names();
        let find = |id: &str| names.iter().find(|(i, _)| *i == id).map(|(_, n)| n.as_str());
        assert_eq!(find("en"), Some("English"));
        assert_eq!(find("fr-FR"), Some("Français"));
        assert_eq!(find("pt"), Some("Português"));
        assert_eq!(find("es"), Some("Español"));
        assert_eq!(find("ru"), Some("Русский"));
    }

    /// Same rule as `locales/fr-FR/main.ftl`: non-breaking space before `: ; ! ?`.
    #[test]
    fn french_uses_non_breaking_spaces() {
        for (n, line) in LANGUAGES[1].source.lines().enumerate() {
            if line.starts_with('#') {
                continue;
            }
            for bad in [" :", " ;", " !", " ?", "« ", " »"] {
                assert!(
                    !line.contains(bad),
                    "fr-FR.ftl line {}: regular space in \"{line}\"",
                    n + 1
                );
            }
        }
    }
}
