//! Internationalization: Fluent files, the [`t!`] macro, language detection and switching.
//!
//! This crate isolates the Fluent library: the rest of the app only sees [`t!`],
//! [`Localizer`] and the language switching functions. It does not depend on GPUI; the
//! `ui` crate redraws the interface when the language changes.
//!
//! ```
//! mixtape_i18n::set_languages(&["fr-FR".parse().unwrap()]);
//! assert_eq!(mixtape_i18n::t!("playlist-tracks", count = 2), "2 pistes");
//! ```

use std::borrow::Cow;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use fluent_bundle::FluentResource;
use fluent_bundle::concurrent::FluentBundle;
use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use unic_langid::langid;

pub use fluent_bundle::{FluentArgs, FluentValue};
pub use unic_langid::LanguageIdentifier;

/// Reference language: it defines all keys and serves as the last fallback.
pub const DEFAULT_LANGUAGE: LanguageIdentifier = langid!("en");

/// Languages bundled with the app.
///
/// To add a language: copy `locales/en`, translate it, then add a line here.
const EMBEDDED: &[(&str, &str)] = &[
    ("en", include_str!("../../../locales/en/main.ftl")),
    ("fr-FR", include_str!("../../../locales/fr-FR/main.ftl")),
];

/// Bundled Fluent sources, as `(language, content)`. Used by the quality tests.
pub fn embedded_sources() -> &'static [(&'static str, &'static str)] {
    EMBEDDED
}

#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    #[error("invalid language identifier: {0:?}")]
    InvalidLanguage(String),
    #[error("invalid Fluent file for {lang}: {details}")]
    Resource { lang: String, details: String },
}

/// Pseudo-localization mode, to spot overflows and hard-coded texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pseudo {
    #[default]
    Off,
    /// Accented texts, about 30% longer.
    Elongated,
    /// Flipped texts, to simulate a right-to-left language.
    Flipped,
}

impl Pseudo {
    fn transform(self) -> Option<fn(&str) -> Cow<'_, str>> {
        fn elongated(s: &str) -> Cow<'_, str> {
            fluent_pseudo::transform(s, false, true)
        }
        fn flipped(s: &str) -> Cow<'_, str> {
            fluent_pseudo::transform(s, true, false)
        }
        match self {
            Pseudo::Off => None,
            Pseudo::Elongated => Some(elongated),
            Pseudo::Flipped => Some(flipped),
        }
    }
}

/// Translations loaded for a list of languages, from the preferred one to the fallback.
pub struct Localizer {
    languages: Vec<LanguageIdentifier>,
    bundles: Vec<FluentBundle<FluentResource>>,
    pseudo: Pseudo,
}

impl fmt::Debug for Localizer {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("Localizer")
            .field("languages", &self.languages)
            .field("pseudo", &self.pseudo)
            .finish_non_exhaustive()
    }
}

impl Localizer {
    /// Localizer on the bundled languages, negotiated with `requested`.
    #[allow(clippy::panic, reason = "bundled translations are embedded and checked by the tests")]
    pub fn new(
        requested: &[LanguageIdentifier],
        pseudo: Pseudo,
    ) -> Self {
        match Self::from_sources(EMBEDDED, requested, pseudo) {
            Ok(localizer) => localizer,
            // Covered by the tests: only happens if a bundled file is broken.
            Err(e) => panic!("bundled translations are invalid: {e}"),
        }
    }

    /// Localizer on arbitrary sources `(language, Fluent content)`.
    ///
    /// Negotiation keeps, in order, the available languages that match the requested ones
    /// (`fr-CA` keeps `fr-FR`), then adds English as a fallback.
    pub fn from_sources(
        sources: &[(&str, &str)],
        requested: &[LanguageIdentifier],
        pseudo: Pseudo,
    ) -> Result<Self, I18nError> {
        let available = sources
            .iter()
            .map(|(id, _)| id.parse().map_err(|_| I18nError::InvalidLanguage((*id).to_owned())))
            .collect::<Result<Vec<LanguageIdentifier>, _>>()?;
        let default = DEFAULT_LANGUAGE;
        let negotiated = negotiate_languages(
            requested,
            &available,
            Some(&default),
            NegotiationStrategy::Filtering,
        );

        let mut languages = Vec::new();
        let mut bundles = Vec::new();
        for lang in negotiated {
            let Some(index) = available.iter().position(|a| a == lang) else {
                continue; // default fallback is missing from the sources
            };
            let resource_error =
                |details: String| I18nError::Resource { lang: lang.to_string(), details };
            let resource = FluentResource::try_new(sources[index].1.to_owned())
                .map_err(|(_, errors)| resource_error(format!("{errors:?}")))?;
            let mut bundle = FluentBundle::new_concurrent(vec![lang.clone()]);
            // Unicode isolation marks only matter for right-to-left languages; re-enable
            // them the day one is added.
            bundle.set_use_isolating(false);
            bundle.set_transform(pseudo.transform());
            bundle
                .add_resource(resource)
                .map_err(|errors| resource_error(format!("{errors:?}")))?;
            languages.push(lang.clone());
            bundles.push(bundle);
        }
        Ok(Self { languages, bundles, pseudo })
    }

    /// Languages actually used, from the most preferred to the last fallback.
    pub fn languages(&self) -> &[LanguageIdentifier] {
        &self.languages
    }

    pub fn pseudo(&self) -> Pseudo {
        self.pseudo
    }

    /// True if one of the loaded languages defines this message.
    pub fn has(
        &self,
        key: &str,
    ) -> bool {
        self.bundles.iter().any(|b| b.has_message(key))
    }

    /// Translates `key`. A key missing from the preferred language is taken from the next
    /// one; missing everywhere, the key itself is returned.
    pub fn format(
        &self,
        key: &str,
        args: Option<&FluentArgs<'_>>,
    ) -> String {
        for bundle in &self.bundles {
            if let Some(message) = bundle.get_message(key)
                && let Some(pattern) = message.value()
            {
                let mut errors = Vec::new();
                return bundle.format_pattern(pattern, args, &mut errors).into_owned();
            }
        }
        key.to_owned()
    }
}

pub fn available_languages() -> Vec<LanguageIdentifier> {
    EMBEDDED.iter().filter_map(|(id, _)| id.parse().ok()).collect()
}

/// Name of a language in that language itself ("Français", "English"), for the settings.
pub fn language_name(lang: &LanguageIdentifier) -> String {
    Localizer::new(std::slice::from_ref(lang), Pseudo::Off).format("language-name", None)
}

/// System preferred languages, from most to least preferred.
pub fn system_languages() -> Vec<LanguageIdentifier> {
    sys_locale::get_locales().filter_map(|l| l.parse().ok()).collect()
}

static CURRENT: LazyLock<RwLock<Arc<Localizer>>> =
    LazyLock::new(|| RwLock::new(Arc::new(Localizer::new(&system_languages(), Pseudo::Off))));

/// Current localizer (default: system languages).
pub fn current() -> Arc<Localizer> {
    Arc::clone(&CURRENT.read().unwrap_or_else(PoisonError::into_inner))
}

/// Replaces the current localizer. The UI must then redraw.
pub fn set_current(localizer: Localizer) {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(localizer);
}

/// Changes the preferred languages while keeping the pseudo-localization mode. `&[]` means
/// English; [`system_languages`] follows the system.
pub fn set_languages(requested: &[LanguageIdentifier]) {
    set_current(Localizer::new(requested, current().pseudo()));
}

/// Enables or disables pseudo-localization while keeping the current languages.
pub fn set_pseudo(pseudo: Pseudo) {
    let languages = current().languages().to_vec();
    set_current(Localizer::new(&languages, pseudo));
}

/// Translates a key with the current localizer.
///
/// ```
/// # use mixtape_i18n::t;
/// let title = t!("share-invite", friend = "Alex", playlist = "Été");
/// let tracks = t!("playlist-tracks", count = 3);
/// ```
#[macro_export]
macro_rules! t {
    ($key:expr $(,)?) => {
        $crate::current().format($key, None)
    };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut args = $crate::FluentArgs::new();
        $( args.set(stringify!($name), $value); )+
        $crate::current().format($key, Some(&args))
    }};
}
