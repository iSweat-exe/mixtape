//! Vérification du contraste texte/fond (WCAG 2, niveau AA).

use std::fmt;

use crate::Theme;

/// Contraste minimal pour du texte courant au niveau WCAG AA.
pub const WCAG_AA: f64 = 4.5;

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastWarning {
    pub foreground: &'static str,
    pub background: &'static str,
    pub ratio: f64,
}

impl fmt::Display for ContrastWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "contraste insuffisant entre {} et {} : {:.2}:1 (WCAG AA : {WCAG_AA}:1)",
            self.foreground, self.background, self.ratio
        )
    }
}

/// Paires texte/fond dont le contraste est vérifié. Les couleurs translucides sont
/// d'abord posées sur `surface`.
pub fn check_contrast(theme: &Theme) -> Vec<ContrastWarning> {
    let c = &theme.colors;
    let pairs = [
        ("text_primary", c.text_primary, "surface", c.surface),
        (
            "text_primary",
            c.text_primary,
            "surface_raised",
            c.surface_raised,
        ),
        ("text_secondary", c.text_secondary, "surface", c.surface),
        (
            "text_secondary",
            c.text_secondary,
            "surface_raised",
            c.surface_raised,
        ),
        ("on_accent", c.on_accent, "accent", c.accent),
    ];
    let base = c.surface.over(crate::Color::BLACK);
    pairs
        .into_iter()
        .filter_map(|(fg_name, fg, bg_name, bg)| {
            let bg = bg.over(base);
            let ratio = fg.over(bg).contrast_ratio(bg);
            (ratio < WCAG_AA).then_some(ContrastWarning {
                foreground: fg_name,
                background: bg_name,
                ratio,
            })
        })
        .collect()
}
