//! Semantic tokens: they describe a role (`accent`), never a color ("blue").
//!
//! Each group exists in two versions: complete (used by the UI) and partial (read from a
//! file, where everything is optional thanks to `extends`).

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

        #[doc = concat!("Partial version of [`", stringify!($name), "`], as read from a file.")]
        #[derive(Debug, Clone, Default, PartialEq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $partial {
            $( pub $field: Option<$ty>, )*
        }

        impl $partial {
            /// Fills the tokens missing from `self` with those of `parent`.
            pub fn or(self, parent: $partial) -> $partial {
                $partial { $( $field: self.$field.or(parent.$field), )* }
            }

            /// Complete version, or `None` after adding the missing tokens to `missing`.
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
    /// UI colors.
    Colors / ColorsPartial, section = "colors" {
        /// Main background.
        surface: Color,
        /// Background of raised elements (cards, menus).
        surface_raised: Color,
        text_primary: Color,
        text_secondary: Color,
        accent: Color,
        /// Text or icon placed on `accent`.
        on_accent: Color,
        border: Color,
        focus_ring: Color,
        success: Color,
        warning: Color,
        danger: Color,
        /// Neutral information (banners, "Info" badges).
        info: Color,
        /// Highlight of the track currently playing.
        now_playing: Color,
    }
}

token_group! {
    /// Colors of service icons. Never used as a button background.
    Providers / ProvidersPartial, section = "providers" {
        spotify: Color,
        ytmusic: Color,
        soundcloud: Color,
    }
}

token_group! {
    /// Coloring of TOML code blocks (theme editor, settings).
    Syntax / SyntaxPartial, section = "syntax" {
        section: Color,
        key: Color,
        string: Color,
        number: Color,
        punct: Color,
    }
}

token_group! {
    /// Corner radii, in logical pixels.
    Shape / ShapePartial, section = "shape" {
        radius_sm: f32,
        radius_md: f32,
        radius_lg: f32,
    }
}

token_group! {
    /// Spacing scale, in logical pixels.
    Space / SpacePartial, section = "space" {
        xs: f32,
        sm: f32,
        md: f32,
        lg: f32,
        xl: f32,
    }
}

token_group! {
    /// Fonts and text sizes (logical pixels).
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
    /// Animation durations, in milliseconds.
    Motion / MotionPartial, section = "motion" {
        fast_ms: u32,
        base_ms: u32,
        slow_ms: u32,
    }
}
