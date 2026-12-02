//! Icônes et polices embarquées. Les icônes communes (coche, fermer…) viennent
//! de `assets/icons/ui`, partagées avec l'application ; celles qui n'existent que
//! dans l'installeur sont dans `crates/installer/assets`.

use std::borrow::Cow;

use gpui::{App, AssetSource, Result, SharedString};

/// Icônes : `(nom servi à GPUI, contenu)`. Des SVG d'une couleur, teints par le texte.
const ICONS: &[(&str, &[u8])] = &[
    ("check.svg", include_bytes!("../../../../assets/icons/ui/check.svg")),
    ("close.svg", include_bytes!("../../../../assets/icons/ui/close.svg")),
    ("alert-circle.svg", include_bytes!("../../../../assets/icons/ui/alert-circle.svg")),
    ("globe.svg", include_bytes!("../../../../assets/icons/ui/globe.svg")),
    ("chevron-down.svg", include_bytes!("../../../../assets/icons/ui/chevron-down.svg")),
    ("chevron-up.svg", include_bytes!("../../../../assets/icons/ui/chevron-up.svg")),
    ("copy.svg", include_bytes!("../../../../assets/icons/ui/copy.svg")),
    ("spotify-arcs.svg", include_bytes!("../../assets/spotify-arcs.svg")),
    ("youtube-play.svg", include_bytes!("../../assets/youtube-play.svg")),
    ("soundcloud.svg", include_bytes!("../../assets/soundcloud.svg")),
    ("sliders.svg", include_bytes!("../../assets/sliders.svg")),
    ("minimize.svg", include_bytes!("../../assets/minimize.svg")),
    ("window-close.svg", include_bytes!("../../assets/window-close.svg")),
];

/// Polices : Inter (texte) et JetBrains Mono (chemins, codes). Elles couvrent le cyrillique.
const FONTS: &[&[u8]] = &[
    include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-Bold.ttf"),
    include_bytes!("../../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/JetBrainsMono-Medium.ttf"),
];

/// Source d'assets de l'installeur.
#[derive(Debug, Clone, Copy, Default)]
pub struct Assets;

fn icon(path: &str) -> Option<&'static [u8]> {
    ICONS.iter().find(|(name, _)| *name == path).map(|(_, bytes)| *bytes)
}

impl AssetSource for Assets {
    fn load(
        &self,
        path: &str,
    ) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icon(path).map(Cow::Borrowed))
    }

    fn list(
        &self,
        path: &str,
    ) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| name.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

/// Enregistre les polices. Renvoie un message en cas d'échec : l'installeur
/// reste utilisable avec la police du système.
pub fn load_fonts(cx: &App) -> Option<String> {
    cx.text_system()
        .add_fonts(FONTS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect())
        .err()
        .map(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_loadable_svg() {
        for (name, bytes) in ICONS {
            assert!(bytes.starts_with(b"<svg"), "{name}");
            assert!(Assets.load(name).unwrap().is_some(), "{name}");
        }
    }

    #[test]
    fn icon_names_are_unique() {
        let names: std::collections::BTreeSet<_> = ICONS.iter().map(|(n, _)| n).collect();
        assert_eq!(names.len(), ICONS.len());
    }

    #[test]
    fn unknown_assets_are_absent_not_errors() {
        assert!(Assets.load("inconnu.svg").unwrap().is_none());
    }

    #[test]
    fn fonts_are_real_font_files() {
        for font in FONTS {
            // TrueType : 0x00010000 ou « true » ; OpenType/CFF : « OTTO ».
            assert!(
                font.starts_with(&[0, 1, 0, 0])
                    || font.starts_with(b"true")
                    || font.starts_with(b"OTTO"),
                "en-tête de police inattendu"
            );
        }
    }

    #[test]
    fn list_filters_by_prefix() {
        assert_eq!(Assets.list("check").unwrap().len(), 1);
        assert_eq!(Assets.list("").unwrap().len(), ICONS.len());
    }
}
