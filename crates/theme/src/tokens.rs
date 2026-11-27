//! Jetons sémantiques : ils décrivent un rôle (`accent`), jamais une couleur (« bleu »).
//!
//! Chaque groupe existe en deux versions : complète (utilisée par l'interface) et
//! partielle (lue depuis un fichier, où tout est facultatif grâce à `extends`).

use serde::Deserialize;

use crate::Color;

macro_rules! token_group {
    (
        $(#[$doc:meta])*
        $name:ident / $partial:ident, section = $section:literal {
            $( $(#[$fdoc:meta])* $field:ident : $ty:ty ),* $(,)?
        }
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            $( $(#[$fdoc])* pub $field: $ty, )*
        }

        #[doc = concat!("Version partielle de [`", stringify!($name), "`], telle que lue dans un fichier.")]
        #[derive(Debug, Clone, Default, PartialEq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $partial {
            $( pub $field: Option<$ty>, )*
        }

        impl $partial {
            /// Complète les jetons absents de `self` avec ceux de `parent`.
            pub fn or(self, parent: $partial) -> $partial {
                $partial { $( $field: self.$field.or(parent.$field), )* }
            }

            /// Version complète, ou `None` en ajoutant les jetons manquants à `missing`.
            pub fn resolve(self, missing: &mut Vec<String>) -> Option<$name> {
                $(
                    if self.$field.is_none() {
                        missing.push(concat!($section, ".", stringify!($field)).to_owned());
                    }
                )*
                Some($name { $( $field: self.$field?, )* })
            }
        }
    };
}

token_group! {
    /// Couleurs de l'interface.
    Colors / ColorsPartial, section = "colors" {
        /// Fond principal.
        surface: Color,
        /// Fond des éléments en relief (cartes, menus).
        surface_raised: Color,
        text_primary: Color,
        text_secondary: Color,
        accent: Color,
        /// Texte ou icône posé sur `accent`.
        on_accent: Color,
        border: Color,
        focus_ring: Color,
        success: Color,
        warning: Color,
        danger: Color,
        /// Information neutre (bandeaux, badges « Info »).
        info: Color,
        /// Mise en évidence de la piste en cours de lecture.
        now_playing: Color,
    }
}

token_group! {
    /// Couleurs des icônes de service. Jamais utilisées comme fond de bouton.
    Providers / ProvidersPartial, section = "providers" {
        spotify: Color,
        ytmusic: Color,
        soundcloud: Color,
    }
}

token_group! {
    /// Coloration des blocs de code TOML (éditeur de thème, réglages).
    Syntax / SyntaxPartial, section = "syntax" {
        section: Color,
        key: Color,
        string: Color,
        number: Color,
        punct: Color,
    }
}

token_group! {
    /// Rayons des coins, en pixels logiques.
    Shape / ShapePartial, section = "shape" {
        radius_sm: f32,
        radius_md: f32,
        radius_lg: f32,
    }
}

token_group! {
    /// Échelle d'espacements, en pixels logiques.
    Space / SpacePartial, section = "space" {
        xs: f32,
        sm: f32,
        md: f32,
        lg: f32,
        xl: f32,
    }
}

token_group! {
    /// Polices et tailles de texte (pixels logiques).
    Typography / TypographyPartial, section = "type" {
        font_ui: String,
        font_mono: String,
        size_sm: f32,
        size_md: f32,
        size_lg: f32,
        size_xl: f32,
    }
}

token_group! {
    /// Durées d'animation, en millisecondes.
    Motion / MotionPartial, section = "motion" {
        fast_ms: u32,
        base_ms: u32,
        slow_ms: u32,
    }
}
