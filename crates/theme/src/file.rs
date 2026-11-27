//! Format TOML d'un fichier de thème.

use serde::Deserialize;

use crate::ThemeError;
use crate::background::BackgroundPartial;
use crate::tokens::{
    ColorsPartial, MotionPartial, ProvidersPartial, ShapePartial, SpacePartial, SyntaxPartial,
    TypographyPartial,
};

/// Version du format de thème comprise par cette version de l'application.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeMeta {
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    /// Thème parent dont on hérite les jetons non définis.
    #[serde(default)]
    pub extends: Option<String>,
    pub schema: u32,
}

/// Jetons d'un fichier, tous facultatifs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartialTokens {
    pub colors: ColorsPartial,
    pub providers: ProvidersPartial,
    pub syntax: SyntaxPartial,
    pub shape: ShapePartial,
    pub space: SpacePartial,
    pub typography: TypographyPartial,
    pub motion: MotionPartial,
    pub background: BackgroundPartial,
}

impl PartialTokens {
    pub fn or(self, parent: PartialTokens) -> PartialTokens {
        PartialTokens {
            colors: self.colors.or(parent.colors),
            providers: self.providers.or(parent.providers),
            syntax: self.syntax.or(parent.syntax),
            shape: self.shape.or(parent.shape),
            space: self.space.or(parent.space),
            typography: self.typography.or(parent.typography),
            motion: self.motion.or(parent.motion),
            background: self.background.or(parent.background),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeFile {
    pub meta: ThemeMeta,
    #[serde(default)]
    pub colors: ColorsPartial,
    #[serde(default)]
    pub providers: ProvidersPartial,
    #[serde(default)]
    pub syntax: SyntaxPartial,
    #[serde(default)]
    pub shape: ShapePartial,
    #[serde(default)]
    pub space: SpacePartial,
    #[serde(default, rename = "type")]
    pub typography: TypographyPartial,
    #[serde(default)]
    pub motion: MotionPartial,
    #[serde(default)]
    pub background: BackgroundPartial,
}

impl ThemeFile {
    pub fn tokens(&self) -> PartialTokens {
        PartialTokens {
            colors: self.colors.clone(),
            providers: self.providers.clone(),
            syntax: self.syntax.clone(),
            shape: self.shape.clone(),
            space: self.space.clone(),
            typography: self.typography.clone(),
            motion: self.motion.clone(),
            background: self.background.clone(),
        }
    }

    /// Lit un fichier de thème. Ne vérifie pas que tous les jetons sont présents :
    /// c'est le rôle de la résolution, qui tient compte de `extends`.
    pub fn parse(source: &str) -> Result<Self, ThemeError> {
        let file: ThemeFile =
            toml::from_str(source).map_err(|e| ThemeError::Parse(e.to_string()))?;
        if file.meta.schema > SCHEMA_VERSION {
            return Err(ThemeError::UnsupportedSchema {
                found: file.meta.schema,
            });
        }
        let id = &file.meta.id;
        let valid_id = !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !valid_id {
            return Err(ThemeError::InvalidId(id.clone()));
        }
        Ok(file)
    }
}
