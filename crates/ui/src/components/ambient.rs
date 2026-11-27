use std::f32::consts::TAU;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_theme::{BackgroundKind, BackgroundMotion, Color};

use crate::{ActiveTheme, glow};

/// Fond « ambiant » : deux halos (sauge en haut à droite, accent en bas à gauche)
/// qui dérivent lentement. À poser en premier enfant d'un conteneur `relative()`.
/// Ne dessine rien si le thème n'a pas `background.kind = "gradient"`.
#[derive(Debug, IntoElement)]
pub struct Ambient {
    /// Intensité relative (la disposition étroite l'atténue, comme la maquette).
    strength: f32,
    /// Dessiné même si le thème n'a pas de fond dégradé (choix des réglages).
    force: bool,
    /// Couleur du halo principal (pochette en cours) au lieu de la sauge.
    tint: Option<Color>,
    /// Halos figés (« Réduire les animations »).
    still: bool,
    /// Voile noir posé par-dessus, de 0 à 1.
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

    pub fn force(mut self, force: bool) -> Self {
        self.force = force;
        self
    }

    pub fn tint(mut self, tint: Option<Color>) -> Self {
        self.tint = tint;
        self
    }

    pub fn still(mut self, still: bool) -> Self {
        self.still = still;
        self
    }

    pub fn dim(mut self, dim: f32) -> Self {
        self.dim = dim.clamp(0.0, 1.0);
        self
    }

    pub fn strength(mut self, strength: f32) -> Self {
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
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
        let halos = if theme.background.motion == BackgroundMotion::Full && !self.still {
            halos
                .with_animation(
                    "ambient-drift",
                    Animation::new(Duration::from_secs(18)).repeat(),
                    |el, t| {
                        let s = (1.0 - (t * TAU).cos()) / 2.0;
                        el.left(px(-40.0 * s)).top(px(30.0 * s))
                    },
                )
                .into_any_element()
        } else {
            halos.into_any_element()
        };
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
