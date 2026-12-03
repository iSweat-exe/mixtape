//! sRGB colors written `#RRGGBB` or `#RRGGBBAA`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(
        r: u8,
        g: u8,
        b: u8,
    ) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) -> Self {
        Self { r, g, b, a }
    }

    /// `0xRRGGBB` (alpha is ignored).
    pub const fn to_rgb_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }

    /// Relative luminance in the WCAG 2 sense (0 = black, 1 = white). Alpha is ignored.
    pub fn relative_luminance(self) -> f64 {
        fn linear(channel: u8) -> f64 {
            let c = f64::from(channel) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        }
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// WCAG contrast ratio between two opaque colors, from 1:1 to 21:1.
    pub fn contrast_ratio(
        self,
        other: Color,
    ) -> f64 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Color obtained by placing `self` (possibly translucent) over an opaque background.
    pub fn over(
        self,
        background: Color,
    ) -> Color {
        let alpha = f64::from(self.a) / 255.0;
        let mix =
            |fg: u8, bg: u8| (f64::from(fg) * alpha + f64::from(bg) * (1.0 - alpha)).round() as u8;
        Color::rgb(mix(self.r, background.r), mix(self.g, background.g), mix(self.b, background.b))
    }

    /// Linear blend: `t = 0` gives `self`, `t = 1` gives `other` (alpha included).
    pub fn mix(
        self,
        other: Color,
        t: f32,
    ) -> Color {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Color::rgba(
            lerp(self.r, other.r),
            lerp(self.g, other.g),
            lerp(self.b, other.b),
            lerp(self.a, other.a),
        )
    }

    /// Version of `self` readable on `background`: blended progressively toward `toward`
    /// (usually `text_primary`) until `min_ratio` is reached. Used for colored text
    /// (danger, success…) and for the accent derived from cover art.
    pub fn readable_on(
        self,
        background: Color,
        toward: Color,
        min_ratio: f64,
    ) -> Color {
        let background = background.over(Color::BLACK);
        (0..=20)
            .map(|step| self.mix(toward, step as f32 / 20.0))
            .find(|c| c.over(background).contrast_ratio(background) >= min_ratio)
            .unwrap_or(toward)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseColorError(pub String);

impl fmt::Display for ParseColorError {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "invalid color {:?}: expected #RRGGBB or #RRGGBBAA", self.0)
    }
}

impl std::error::Error for ParseColorError {}

impl FromStr for Color {
    type Err = ParseColorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ParseColorError(s.to_owned());
        let hex = s.strip_prefix('#').ok_or_else(err)?;
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(err());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| err());
        let a = if hex.len() == 8 { byte(6)? } else { 255 };
        Ok(Color::rgba(byte(0)?, byte(2)?, byte(4)?, a))
    }
}

impl fmt::Display for Color {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)?;
        if self.a != 255 {
            write!(f, "{:02X}", self.a)?;
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_display() {
        assert_eq!("#7C5CFF".parse(), Ok(Color::rgb(0x7C, 0x5C, 0xFF)));
        assert_eq!("#7c5cff80".parse(), Ok(Color::rgba(0x7C, 0x5C, 0xFF, 0x80)));
        assert_eq!(Color::rgba(1, 2, 3, 4).to_string(), "#01020304");
        assert_eq!(Color::rgb(1, 2, 3).to_string(), "#010203");
        for bad in ["7C5CFF", "#FFF", "#GGGGGG", "#12345", "", "#éééééé"] {
            assert!(bad.parse::<Color>().is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn contrast() {
        assert!((Color::BLACK.contrast_ratio(Color::WHITE) - 21.0).abs() < 1e-9);
        assert!((Color::WHITE.contrast_ratio(Color::WHITE) - 1.0).abs() < 1e-9);
        // The "Aurora" example from the architecture doc: white on #7C5CFF ≈ 4.3:1.
        let r = Color::WHITE.contrast_ratio(Color::rgb(0x7C, 0x5C, 0xFF));
        assert!(r > 4.2 && r < 4.5, "{r}");
    }

    #[test]
    fn mix_and_readable() {
        assert_eq!(Color::BLACK.mix(Color::WHITE, 0.0), Color::BLACK);
        assert_eq!(Color::BLACK.mix(Color::WHITE, 1.0), Color::WHITE);
        assert_eq!(Color::BLACK.mix(Color::WHITE, 0.5), Color::rgb(128, 128, 128));

        // Bobine's "danger" (#E77B6B) on a light background: too pale, so we darken it.
        let danger: Color = "#E77B6B".parse().unwrap();
        let light_bg: Color = "#F7F4EE".parse().unwrap();
        let ink: Color = "#1D1A16".parse().unwrap();
        assert!(danger.contrast_ratio(light_bg) < 4.5);
        let fixed = danger.readable_on(light_bg, ink, 4.5);
        assert!(fixed.contrast_ratio(light_bg) >= 4.5);
        assert_ne!(fixed, ink, "we keep a red hue");

        // Already readable: unchanged.
        assert_eq!(Color::WHITE.readable_on(Color::BLACK, Color::WHITE, 4.5), Color::WHITE);
    }

    #[test]
    fn alpha_compositing() {
        let half_white = Color::rgba(255, 255, 255, 128);
        assert_eq!(half_white.over(Color::BLACK), Color::rgb(128, 128, 128));
        assert_eq!(Color::WHITE.over(Color::BLACK), Color::WHITE);
    }
}
