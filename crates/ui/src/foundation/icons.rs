//! Service icons, in color.
//!
//! GPUI's `svg()` draws a single-color mask: it suits UI icons, not logos. Logos
//! therefore go through `img()`, which renders the SVG in color.

use std::sync::{Arc, LazyLock};

use gpui::{Image, ImageFormat, Img, Styled, img, px};
use mixtape_core::ProviderId;

fn svg_image(bytes: &'static [u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
}

static SPOTIFY: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/spotify.svg")));
static YTMUSIC: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/ytmusic.svg")));
static SOUNDCLOUD: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/soundcloud.svg")));
static APPLEMUSIC: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/applemusic.svg")));
static DEEZER: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/deezer.svg")));
static TIDAL: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/tidal.svg")));
static LOCAL: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/icons/local.svg")));

static FLAG_GB: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg_image(include_bytes!("../../../../assets/flags/gb.svg")));

/// United Kingdom flag (language picker), in color.
pub fn flag_gb(width: f32) -> Img {
    img(Arc::clone(&FLAG_GB)).w(px(width)).h(px(width / 2.0)).flex_none()
}

/// Service logo, 14 px tall as in the mockup.
pub fn service_icon(provider: ProviderId) -> Img {
    service_icon_sized(provider, 14.0)
}

/// Service logo at the requested height (12 px in result rows).
pub fn service_icon_sized(
    provider: ProviderId,
    height: f32,
) -> Img {
    let (image, width) = match provider {
        ProviderId::Spotify => (&*SPOTIFY, 14.0),
        ProviderId::YtMusic => (&*YTMUSIC, 16.0),
        ProviderId::SoundCloud => (&*SOUNDCLOUD, 20.0),
        ProviderId::AppleMusic => (&*APPLEMUSIC, 14.0),
        ProviderId::Deezer => (&*DEEZER, 14.0),
        ProviderId::Tidal => (&*TIDAL, 14.0),
        ProviderId::Local => (&*LOCAL, 14.0),
    };
    let scale = height / 14.0;
    img(Arc::clone(image)).w(px(width * scale)).h(px(height)).flex_none()
}
