use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_theme::{BackgroundKind, Color};

use crate::{ActiveTheme, glow};

/// "Ambient" background: two glows (sage at top right, accent at bottom left) that
/// drift slowly. To be placed as the first child of a `relative()` container. Draws
/// nothing if the theme has no `background.kind = "gradient"`.
#[derive(Debug, IntoElement)]
pub struct Ambient {
    /// Relative intensity (the narrow layout attenuates it, as in the mockup).
    strength: f32,
    /// Drawn even if the theme has no gradient background (settings choice).
    force: bool,
    /// Color of the main glow (current cover) instead of the sage.
    tint: Option<Color>,
    /// Glows frozen ("Reduce motion").
    still: bool,
    /// Black veil laid on top, from 0 to 1.
    dim: f32,
}

impl Ambient {
    pub fn new() -> Self {
        Self {
            strength: 1.0,
            force: false,
            tint: None,
            still: false,
            dim: 0.0,
        }
    }

    pub fn force(
        mut self,
        force: bool,
    ) -> Self {
        self.force = force;
        self
    }

    pub fn tint(
        mut self,
        tint: Option<Color>,
    ) -> Self {
        self.tint = tint;
        self
    }

    pub fn still(
        mut self,
        still: bool,
    ) -> Self {
        self.still = still;
        self
    }

    pub fn dim(
        mut self,
        dim: f32,
    ) -> Self {
        self.dim = dim.clamp(0.0, 1.0);
        self
    }

    pub fn strength(
        mut self,
        strength: f32,
    ) -> Self {
        self.strength = strength.clamp(0.0, 1.0);
        self
    }
}

impl Default for Ambient {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Ambient {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        if !self.force && theme.background.kind != BackgroundKind::Gradient {
            return div().into_any_element();
        }
        let sage = self.tint.unwrap_or(Color::rgb(0x8F, 0xB8, 0xA8));
        let halos = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                glow::halo(sage, 0.30 * self.strength, 1400.0, 820.0)
                    .top(px(-420.0))
                    .right(px(-360.0)),
            )
            .child(
                glow::halo(theme.colors.accent, 0.16 * self.strength, 1100.0, 760.0)
                    .bottom(px(-420.0))
                    .left(px(-120.0)),
            );
        // No animated drift: a layout animation redraws the whole window on each
        // frame, which makes scrolling long lists janky.
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .overflow_hidden()
            .child(halos)
            .when(self.dim > 0.0, |d| {
                d.child(div().absolute().top_0().left_0().size_full().bg(hsla(
                    0.0,
                    0.0,
                    0.0,
                    self.dim * 0.5,
                )))
            })
            .into_any_element()
    }
}
