use gpui::{Hsla, Rgba};
use mixtape_theme::Color;

pub trait ToHsla {
    fn hsla(self) -> Hsla;
    /// Same color, with opacity multiplied by `alpha` (0 to 1).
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
