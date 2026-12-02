//! Fond de fenêtre : uni, dégradé ambiant, image, vidéo ou pochette en cours.
//!
//! Contrairement aux autres sections, tout y est facultatif : une valeur absente
//! prend sa valeur par défaut au lieu d'être signalée comme manquante.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundKind {
    /// Fond uni `surface`.
    #[default]
    None,
    /// Dégradé ambiant aux couleurs du thème.
    Gradient,
    /// Image du dossier du thème (`file`).
    Image,
    /// Vidéo en boucle du dossier du thème (`file`).
    Video,
    /// Pochette de la piste en cours, floutée.
    Artwork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundMotion {
    #[default]
    Full,
    /// Fond figé, boucles coupées.
    Reduced,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Background {
    pub kind: BackgroundKind,
    /// Fichier relatif au dossier du thème, pour `image` et `video`.
    pub file: Option<String>,
    /// Voile noir posé sur le fond, de 0 à 1.
    pub dim: f32,
    /// Rayon de flou en pixels, appliqué une fois au chargement.
    pub blur: f32,
    /// Opacité des surfaces posées sur le fond, de 0 à 1.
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

    /// Valeurs par défaut pour ce qui manque, bornes appliquées. Une image ou une
    /// vidéo sans fichier ajoute `background.file` aux jetons manquants.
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
