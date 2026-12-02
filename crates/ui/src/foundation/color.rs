use gpui::{Hsla, Rgba};
use mixtape_theme::Color;

/// Conversion des couleurs du thème vers GPUI.
pub trait ToHsla {
    fn hsla(self) -> Hsla;
    /// Même couleur, opacité multipliée par `alpha` (de 0 à 1).
    fn alpha(
        self,
        alpha: f32,
    ) -> Hsla;
}

impl ToHsla for Color {
    fn hsla(self) -> Hsla {
        let channel = |c: u8| f32::from(c) / 255.0;
        Rgba {
            r: channel(self.r),
            g: channel(self.g),
            b: channel(self.b),
            a: channel(self.a),
        }
        .into()
    }

    fn alpha(
        self,
        alpha: f32,
    ) -> Hsla {
        let mut color = self.hsla();
        color.a *= alpha.clamp(0.0, 1.0);
        color
    }
}
