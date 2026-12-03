//! Internationalisation : fichiers Fluent, macro [`t!`], détection et changement de langue.
//!
//! Ce crate isole la bibliothèque Fluent : le reste de l'application ne voit que
//! [`t!`], [`Localizer`] et les fonctions de changement de langue. Il ne dépend pas
//! de GPUI ; le crate `ui` redessine l'interface quand la langue change.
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

/// Langue de référence : elle définit toutes les clés et sert de dernier repli.
pub const DEFAULT_LANGUAGE: LanguageIdentifier = langid!("en");

/// Langues livrées avec l'application.
///
/// Pour ajouter une langue : copier `locales/en`, traduire, puis ajouter une ligne ici.
const EMBEDDED: &[(&str, &str)] = &[
    ("en", include_str!("../../../locales/en/main.ftl")),
    ("fr-FR", include_str!("../../../locales/fr-FR/main.ftl")),
];

/// Sources Fluent livrées, sous la forme `(langue, contenu)`. Sert aux tests de qualité.
pub fn embedded_sources() -> &'static [(&'static str, &'static str)] {
    EMBEDDED
}

#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    #[error("identifiant de langue invalide : {0:?}")]
    InvalidLanguage(String),
    #[error("fichier Fluent invalide pour {lang} : {details}")]
    Resource { lang: String, details: String },
}

/// Mode de pseudo-localisation, pour repérer les débordements et les textes en dur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pseudo {
    #[default]
    Off,
    /// Textes accentués et allongés d'environ 30 %.
    Elongated,
    /// Textes retournés, pour simuler une langue de droite à gauche.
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

/// Traductions chargées pour une liste de langues, de la préférée au repli.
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
    /// Localiseur sur les langues livrées, négociées avec `requested`.
    #[allow(
        clippy::panic,
        reason = "les traductions livrées sont embarquées et vérifiées par les tests"
    )]
    pub fn new(
        requested: &[LanguageIdentifier],
        pseudo: Pseudo,
    ) -> Self {
        match Self::from_sources(EMBEDDED, requested, pseudo) {
            Ok(localizer) => localizer,
            // Couvert par les tests : n'arrive que si un fichier livré est cassé.
            Err(e) => panic!("traductions livrées invalides : {e}"),
        }
    }

    /// Localiseur sur des sources quelconques `(langue, contenu Fluent)`.
    ///
    /// La négociation garde, dans l'ordre, les langues disponibles qui correspondent
    /// aux langues demandées (`fr-CA` retient `fr-FR`), puis ajoute l'anglais en repli.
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
                continue; // repli par défaut absent des sources
            };
            let resource_error =
                |details: String| I18nError::Resource { lang: lang.to_string(), details };
            let resource = FluentResource::try_new(sources[index].1.to_owned())
                .map_err(|(_, errors)| resource_error(format!("{errors:?}")))?;
            let mut bundle = FluentBundle::new_concurrent(vec![lang.clone()]);
            // Les marques d'isolation Unicode ne servent qu'aux langues de droite à
            // gauche ; à réactiver le jour où on en ajoute une.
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

    /// Langues effectivement utilisées, de la préférée au dernier repli.
    pub fn languages(&self) -> &[LanguageIdentifier] {
        &self.languages
    }

    pub fn pseudo(&self) -> Pseudo {
        self.pseudo
    }

    /// Vrai si une des langues chargées définit ce message.
    pub fn has(
        &self,
        key: &str,
    ) -> bool {
        self.bundles.iter().any(|b| b.has_message(key))
    }

    /// Traduit `key`. Une clé absente de la langue préférée est prise dans la
    /// suivante ; absente partout, la clé elle-même est renvoyée.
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

/// Langues livrées avec l'application.
pub fn available_languages() -> Vec<LanguageIdentifier> {
    EMBEDDED.iter().filter_map(|(id, _)| id.parse().ok()).collect()
}

/// Nom d'une langue dans cette langue même (« Français », « English »), pour les réglages.
pub fn language_name(lang: &LanguageIdentifier) -> String {
    Localizer::new(std::slice::from_ref(lang), Pseudo::Off).format("language-name", None)
}

/// Langues préférées du système, de la plus à la moins préférée.
pub fn system_languages() -> Vec<LanguageIdentifier> {
    sys_locale::get_locales().filter_map(|l| l.parse().ok()).collect()
}

static CURRENT: LazyLock<RwLock<Arc<Localizer>>> =
    LazyLock::new(|| RwLock::new(Arc::new(Localizer::new(&system_languages(), Pseudo::Off))));

/// Localiseur courant (par défaut : langues du système).
pub fn current() -> Arc<Localizer> {
    Arc::clone(&CURRENT.read().unwrap_or_else(PoisonError::into_inner))
}

/// Remplace le localiseur courant. L'interface doit ensuite se redessiner.
pub fn set_current(localizer: Localizer) {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(localizer);
}

/// Change les langues préférées en gardant le mode de pseudo-localisation.
/// `&[]` revient à l'anglais ; [`system_languages`] suit le système.
pub fn set_languages(requested: &[LanguageIdentifier]) {
    set_current(Localizer::new(requested, current().pseudo()));
}

/// Active ou désactive la pseudo-localisation en gardant les langues courantes.
pub fn set_pseudo(pseudo: Pseudo) {
    let languages = current().languages().to_vec();
    set_current(Localizer::new(&languages, pseudo));
}

/// Traduit une clé avec le localiseur courant.
///
/// ```
/// # use mixtape_i18n::t;
/// let titre = t!("share-invite", friend = "Alex", playlist = "Été");
/// let pistes = t!("playlist-tracks", count = 3);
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
