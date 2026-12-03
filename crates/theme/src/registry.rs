//! All known themes (bundled + user) and inheritance resolution.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::background::Background;
use crate::file::{PartialTokens, ThemeFile, ThemeKind};
use crate::tokens::{Colors, Motion, Providers, Shape, Space, Syntax, Typography};
use crate::{FileError, ThemeError};

pub const DEFAULT_DARK: &str = "bobine-dark";
pub const DEFAULT_LIGHT: &str = "bobine-light";

/// Themes bundled with the app, embedded in the binary.
const BUILTIN: &[&str] = &[
    include_str!("../../../themes/bobine-dark.toml"),
    include_str!("../../../themes/bobine-light.toml"),
    include_str!("../../../themes/aurora.toml"),
];

/// Fully resolved theme: every token has a value.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    pub colors: Colors,
    pub providers: Providers,
    pub syntax: Syntax,
    pub shape: Shape,
    pub space: Space,
    pub typography: Typography,
    pub motion: Motion,
    pub background: Background,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    BuiltIn,
    User(PathBuf),
}

/// Summary of a theme, for the settings list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeInfo<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: ThemeKind,
    pub origin: &'a Origin,
}

#[derive(Debug, Clone)]
struct Entry {
    file: ThemeFile,
    origin: Origin,
}

#[derive(Debug, Clone, Default)]
pub struct ThemeRegistry {
    entries: BTreeMap<String, Entry>,
    errors: Vec<FileError>,
}

impl ThemeRegistry {
    /// Empty registry, without even the bundled themes.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Registry holding the themes bundled with the app.
    #[allow(clippy::panic, reason = "bundled themes are embedded and checked by the tests")]
    pub fn with_builtins() -> Self {
        let mut registry = Self::empty();
        for source in BUILTIN {
            if let Err(e) = registry.add(source, Origin::BuiltIn) {
                // Covered by the tests: only happens if a bundled theme is broken.
                panic!("bundled theme is invalid: {e}");
            }
        }
        registry
    }

    /// Adds a theme from its TOML text and returns its id.
    pub fn add(
        &mut self,
        source: &str,
        origin: Origin,
    ) -> Result<String, ThemeError> {
        let file = ThemeFile::parse(source)?;
        let id = file.meta.id.clone();
        if let Some(existing) = self.entries.get(&id) {
            return Err(match &existing.origin {
                Origin::BuiltIn => ThemeError::Reserved(id),
                Origin::User(other) => ThemeError::Duplicate { id, other: other.clone() },
            });
        }
        self.entries.insert(id.clone(), Entry { file, origin });
        Ok(id)
    }

    /// Loads every `*.toml` in a folder. An invalid file is recorded in
    /// [`errors`](Self::errors) without preventing the others from loading. A missing
    /// folder is not an error.
    pub fn load_dir(
        &mut self,
        dir: &Path,
    ) {
        let read = match std::fs::read_dir(dir) {
            Ok(read) => read,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                self.errors
                    .push(FileError { path: dir.to_owned(), error: ThemeError::Io(e.to_string()) });
                return;
            }
        };
        let mut paths: Vec<PathBuf> = read
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| p.is_file() && is_theme_file(p))
            .collect();
        // Deterministic order, so duplicates are always reported on the same file.
        paths.sort();

        for path in paths {
            let result = std::fs::read_to_string(&path)
                .map_err(|e| ThemeError::Io(e.to_string()))
                .and_then(|src| self.add(&src, Origin::User(path.clone())));
            if let Err(error) = result {
                self.errors.push(FileError { path, error });
            }
        }
    }

    /// Errors met while loading user files.
    pub fn errors(&self) -> &[FileError] {
        &self.errors
    }

    pub fn contains(
        &self,
        id: &str,
    ) -> bool {
        self.entries.contains_key(id)
    }

    /// Known themes, sorted by id.
    pub fn list(&self) -> impl Iterator<Item = ThemeInfo<'_>> {
        self.entries.iter().map(|(id, e)| ThemeInfo {
            id,
            name: &e.file.meta.name,
            kind: e.file.meta.kind,
            origin: &e.origin,
        })
    }

    /// Resolves a theme by following its `extends` chain.
    pub fn resolve(
        &self,
        id: &str,
    ) -> Result<Theme, ThemeError> {
        let mut chain: Vec<&Entry> = Vec::new();
        let mut visited: Vec<&str> = Vec::new();
        let mut current = id;
        loop {
            if visited.contains(&current) {
                let mut cycle: Vec<String> = visited.iter().map(|s| (*s).to_owned()).collect();
                cycle.push(current.to_owned());
                return Err(ThemeError::Cycle(cycle));
            }
            let entry = self
                .entries
                .get(current)
                .ok_or_else(|| ThemeError::Unknown(current.to_owned()))?;
            visited.push(current);
            chain.push(entry);
            match &entry.file.meta.extends {
                Some(parent) => current = parent,
                None => break,
            }
        }

        let tokens = chain
            .iter()
            .map(|e| e.file.tokens())
            .reduce(PartialTokens::or)
            .unwrap_or_default();

        let mut missing = Vec::new();
        let colors = tokens.colors.resolve(&mut missing);
        let providers = tokens.providers.resolve(&mut missing);
        let syntax = tokens.syntax.resolve(&mut missing);
        let shape = tokens.shape.resolve(&mut missing);
        let space = tokens.space.resolve(&mut missing);
        let typography = tokens.typography.resolve(&mut missing);
        let motion = tokens.motion.resolve(&mut missing);
        let background = tokens.background.resolve(&mut missing);

        let (
            Some(colors),
            Some(providers),
            Some(syntax),
            Some(shape),
            Some(space),
            Some(typography),
            Some(motion),
            Some(background),
        ) = (colors, providers, syntax, shape, space, typography, motion, background)
        else {
            return Err(ThemeError::Missing(missing));
        };
        let meta = &chain[0].file.meta;
        Ok(Theme {
            id: meta.id.clone(),
            name: meta.name.clone(),
            kind: meta.kind,
            colors,
            providers,
            syntax,
            shape,
            space,
            typography,
            motion,
            background,
        })
    }
}

pub(crate) fn is_theme_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
}
