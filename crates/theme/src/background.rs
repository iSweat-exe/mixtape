//! Window background: solid, ambient gradient, image, video or the current cover art.
//!
//! Unlike the other sections, everything here is optional: a missing value takes its
//! default instead of being reported as missing.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundKind {
    /// Solid `surface` background.
    #[default]
    None,
    /// Ambient gradient in the theme's colors.
    Gradient,
    /// Image from the theme folder (`file`).
    Image,
    /// Looping video from the theme folder (`file`).
    Video,
    /// Blurred cover art of the current track.
    Artwork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundMotion {
    #[default]
    Full,
    /// Frozen background, loops stopped.
    Reduced,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Background {
    pub kind: BackgroundKind,
    /// File relative to the theme folder, for `image` and `video`.
    pub file: Option<String>,
    /// Black veil over the background, from 0 to 1.
    pub dim: f32,
    /// Blur radius in pixels, applied once at load.
    pub blur: f32,
    /// Opacity of surfaces placed over the background, from 0 to 1.
    pub glass: f32,
    pub motion: BackgroundMotion,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            kind: BackgroundKind::None,
            file: None,
            dim: 0.0,
            blur: 0.0,
            glass: 1.0,
            motion: BackgroundMotion::Full,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundPartial {
    pub kind: Option<BackgroundKind>,
    pub file: Option<String>,
    pub dim: Option<f32>,
    pub blur: Option<f32>,
    pub glass: Option<f32>,
    pub motion: Option<BackgroundMotion>,
}

impl BackgroundPartial {
    pub fn or(
        self,
        parent: BackgroundPartial,
    ) -> BackgroundPartial {
        BackgroundPartial {
            kind: self.kind.or(parent.kind),
            file: self.file.or(parent.file),
            dim: self.dim.or(parent.dim),
            blur: self.blur.or(parent.blur),
            glass: self.glass.or(parent.glass),
            motion: self.motion.or(parent.motion),
        }
    }

    /// Default values for what is missing, bounds applied. An image or video without a
    /// file adds `background.file` to the missing tokens.
    pub fn resolve(
        self,
        missing: &mut Vec<String>,
    ) -> Option<Background> {
        let d = Background::default();
        let kind = self.kind.unwrap_or(d.kind);
        if matches!(kind, BackgroundKind::Image | BackgroundKind::Video) && self.file.is_none() {
            missing.push("background.file".to_owned());
            return None;
        }
        let unit = |v: Option<f32>, default: f32| {
            v.filter(|x| !x.is_nan()).unwrap_or(default).clamp(0.0, 1.0)
        };
        Some(Background {
            kind,
            file: self.file,
            dim: unit(self.dim, d.dim),
            blur: self.blur.filter(|x| !x.is_nan()).unwrap_or(d.blur).max(0.0),
            glass: unit(self.glass, d.glass),
            motion: self.motion.unwrap_or(d.motion),
        })
    }
}
