use gpui::Hsla;
use mixtape_theme::{Color, Theme};

use crate::ToHsla;
use crate::assets::IconName;

/// Ton sémantique des badges, bandeaux, toasts et états vides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

pub(crate) struct ToneColors {
    /// Texte et icône, toujours lisibles (contraste 4,5:1 sur `surface`).
    pub fg: Hsla,
    pub bg: Hsla,
    pub border: Hsla,
}

impl Tone {
    pub(crate) fn colors(
        self,
        theme: &Theme,
    ) -> ToneColors {
        let c = &theme.colors;
        let soft = |base: Color, bg: f32, border: f32| ToneColors {
            fg: readable(base, theme).hsla(),
            bg: base.alpha(bg),
            border: base.alpha(border),
        };
        match self {
            Tone::Neutral => ToneColors {
                fg: c.text_primary.mix(c.text_secondary, 0.35).hsla(),
                bg: c.text_primary.alpha(0.08),
                border: c.text_primary.alpha(0.16),
            },
            Tone::Accent => ToneColors {
                fg: c.on_accent.hsla(),
                bg: c.accent.hsla(),
                border: c.accent.alpha(0.5),
            },
            Tone::Success => soft(c.success, 0.12, 0.30),
            Tone::Warning => soft(c.warning, 0.12, 0.30),
            Tone::Danger => soft(c.danger, 0.14, 0.35),
            Tone::Info => soft(c.info, 0.10, 0.28),
        }
    }

    pub(crate) fn icon(self) -> IconName {
        match self {
            Tone::Neutral | Tone::Info => IconName::Info,
            Tone::Accent => IconName::Star,
            Tone::Success => IconName::Check,
            Tone::Warning => IconName::Warning,
            Tone::Danger => IconName::Close,
        }
    }
}

/// Couleur sémantique rendue lisible comme texte sur le fond du thème.
pub(crate) fn readable(
    color: Color,
    theme: &Theme,
) -> Color {
    color.readable_on(theme.colors.surface, theme.colors.text_primary, 4.5)
}
