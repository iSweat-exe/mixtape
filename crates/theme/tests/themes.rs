use std::sync::mpsc;
use std::time::Duration;

use mixtape_theme::*;

const ACCENT_ONLY: &str = r##"
[meta]
id = "mon-accent"
name = "Mon accent"
kind = "dark"
extends = "bobine-dark"
schema = 1

[colors]
accent = "#22AAFF"
"##;

fn user_dir_with(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, src) in files {
        std::fs::write(dir.path().join(name), src).unwrap();
    }
    dir
}

#[test]
fn builtins_resolve_without_contrast_warnings() {
    let registry = ThemeRegistry::with_builtins();
    let ids: Vec<_> = registry.list().map(|t| t.id).collect();
    assert_eq!(ids, ["aurora", "bobine-dark", "bobine-light"]);
    for info in registry.list() {
        let theme = registry.resolve(info.id).unwrap();
        assert_eq!(check_contrast(&theme), vec![], "thème {}", info.id);
    }
    assert_eq!(
        registry.resolve(DEFAULT_LIGHT).unwrap().kind,
        ThemeKind::Light
    );
}

#[test]
fn extends_inherits_missing_tokens() {
    let mut registry = ThemeRegistry::with_builtins();
    registry.add(ACCENT_ONLY, Origin::User("x".into())).unwrap();
    let child = registry.resolve("mon-accent").unwrap();
    let parent = registry.resolve(DEFAULT_DARK).unwrap();
    assert_eq!(child.colors.accent, "#22AAFF".parse().unwrap());
    assert_eq!(child.colors.surface, parent.colors.surface);
    assert_eq!(child.shape, parent.shape);
    assert_eq!(child.typography, parent.typography);
    assert_eq!(child.name, "Mon accent");
}

#[test]
fn grandchild_overrides_win() {
    let mut registry = ThemeRegistry::with_builtins();
    registry.add(ACCENT_ONLY, Origin::User("a".into())).unwrap();
    let grandchild = r##"
[meta]
id = "petit-enfant"
name = "Petit enfant"
kind = "dark"
extends = "mon-accent"
schema = 1
[shape]
radius_md = 2
"##;
    registry.add(grandchild, Origin::User("b".into())).unwrap();
    let t = registry.resolve("petit-enfant").unwrap();
    assert_eq!(t.shape.radius_md, 2.0);
    assert_eq!(t.colors.accent, "#22AAFF".parse().unwrap());
}

#[test]
fn missing_tokens_are_listed() {
    let mut registry = ThemeRegistry::empty();
    let src = r##"
[meta]
id = "incomplet"
name = "Incomplet"
kind = "light"
schema = 1
[colors]
surface = "#FFFFFF"
"##;
    registry.add(src, Origin::User("x".into())).unwrap();
    let Err(ThemeError::Missing(missing)) = registry.resolve("incomplet") else {
        panic!("jetons manquants attendus");
    };
    assert!(missing.contains(&"colors.accent".to_owned()));
    assert!(missing.contains(&"type.font_ui".to_owned()));
    assert!(!missing.contains(&"colors.surface".to_owned()));
}

#[test]
fn cycle_and_unknown_parent() {
    let theme = |id: &str, parent: &str| {
        format!(
            "[meta]\nid = \"{id}\"\nname = \"{id}\"\nkind = \"dark\"\nextends = \"{parent}\"\nschema = 1\n"
        )
    };
    let mut registry = ThemeRegistry::empty();
    registry
        .add(&theme("a", "b"), Origin::User("a".into()))
        .unwrap();
    registry
        .add(&theme("b", "a"), Origin::User("b".into()))
        .unwrap();
    registry
        .add(&theme("orphelin", "absent"), Origin::User("c".into()))
        .unwrap();
    assert_eq!(
        registry.resolve("a"),
        Err(ThemeError::Cycle(vec!["a".into(), "b".into(), "a".into()]))
    );
    assert_eq!(
        registry.resolve("orphelin"),
        Err(ThemeError::Unknown("absent".into()))
    );
}

#[test]
fn parse_errors() {
    let typo = ACCENT_ONLY.replace("accent =", "acent =");
    assert!(matches!(ThemeFile::parse(&typo), Err(ThemeError::Parse(_))));

    let bad_color = ACCENT_ONLY.replace("#22AAFF", "bleu");
    let Err(ThemeError::Parse(msg)) = ThemeFile::parse(&bad_color) else {
        panic!()
    };
    assert!(msg.contains("couleur invalide"), "{msg}");

    let future = ACCENT_ONLY.replace("schema = 1", "schema = 2");
    assert_eq!(
        ThemeFile::parse(&future),
        Err(ThemeError::UnsupportedSchema { found: 2 })
    );

    let bad_id = ACCENT_ONLY.replace("mon-accent", "Mon Accent");
    assert!(matches!(
        ThemeFile::parse(&bad_id),
        Err(ThemeError::InvalidId(_))
    ));
}

#[test]
fn load_dir_keeps_good_files_and_reports_bad_ones() {
    let reserved = ACCENT_ONLY.replace("mon-accent", "bobine-dark");
    let dir = user_dir_with(&[
        ("bon.toml", ACCENT_ONLY),
        ("casse.toml", "ceci n'est pas du TOML ["),
        ("reserve.toml", &reserved),
        ("doublon.toml", ACCENT_ONLY),
        ("ignore.txt", "pas un thème"),
    ]);
    let mut registry = ThemeRegistry::with_builtins();
    registry.load_dir(dir.path());
    assert!(registry.contains("mon-accent"));

    let mut errors: Vec<_> = registry
        .errors()
        .iter()
        .map(|e| (e.path.file_name().unwrap().to_str().unwrap(), &e.error))
        .collect();
    errors.sort_by_key(|(name, _)| *name);
    assert_eq!(errors.len(), 3, "{errors:?}");
    // Fichiers lus par ordre alphabétique : « bon » est chargé, « doublon » est refusé.
    assert!(matches!(errors[0], ("casse.toml", ThemeError::Parse(_))));
    assert!(matches!(
        errors[1],
        ("doublon.toml", ThemeError::Duplicate { .. })
    ));
    assert!(matches!(
        errors[2],
        ("reserve.toml", ThemeError::Reserved(_))
    ));

    // Dossier absent : pas d'erreur.
    let mut registry = ThemeRegistry::with_builtins();
    registry.load_dir(&dir.path().join("absent"));
    assert!(registry.errors().is_empty());
}

#[test]
fn contrast_warning_on_low_contrast() {
    let mut registry = ThemeRegistry::with_builtins();
    let src = ACCENT_ONLY.replace("accent = \"#22AAFF\"", "text_secondary = \"#3A3D44\"");
    registry.add(&src, Origin::User("x".into())).unwrap();
    let warnings = check_contrast(&registry.resolve("mon-accent").unwrap());
    assert!(!warnings.is_empty());
    assert!(warnings.iter().all(|w| w.foreground == "text_secondary"));
    assert!(warnings[0].to_string().contains("WCAG AA"));
}

#[test]
fn follow_system() {
    let choice = ThemeChoice::default();
    assert_eq!(choice.theme_id(Appearance::Light), DEFAULT_LIGHT);
    assert_eq!(choice.theme_id(Appearance::Dark), DEFAULT_DARK);
    assert_eq!(
        ThemeChoice::Fixed("aurora".into()).theme_id(Appearance::Light),
        "aurora"
    );

    let mut manager = ThemeManager::new(None, choice, Appearance::Dark);
    assert_eq!(manager.current().id, DEFAULT_DARK);
    assert!(manager.set_appearance(Appearance::Light));
    assert_eq!(manager.current().id, DEFAULT_LIGHT);
    assert!(
        !manager.set_appearance(Appearance::Light),
        "rien n'a changé"
    );
}

#[test]
fn broken_theme_keeps_previous_one() {
    let dir = user_dir_with(&[("mien.toml", ACCENT_ONLY)]);
    let mut manager = ThemeManager::new(
        Some(dir.path().to_owned()),
        ThemeChoice::Fixed("mon-accent".into()),
        Appearance::Dark,
    );
    assert_eq!(manager.current().id, "mon-accent");
    assert!(manager.error().is_none());

    // L'utilisateur casse son fichier en l'éditant.
    std::fs::write(dir.path().join("mien.toml"), "[meta\n").unwrap();
    assert!(!manager.reload());
    assert_eq!(
        manager.current().id,
        "mon-accent",
        "le thème précédent reste affiché"
    );
    assert_eq!(
        manager.error(),
        Some(&ThemeError::Unknown("mon-accent".into()))
    );
    assert_eq!(manager.file_errors().len(), 1);

    // Puis le répare avec un autre accent.
    std::fs::write(
        dir.path().join("mien.toml"),
        ACCENT_ONLY.replace("22AAFF", "33BB00"),
    )
    .unwrap();
    assert!(manager.reload());
    assert!(manager.error().is_none());
    assert_eq!(manager.current().colors.accent, "#33BB00".parse().unwrap());
}

#[test]
fn unknown_choice_falls_back_to_default() {
    let manager = ThemeManager::new(None, ThemeChoice::Fixed("absent".into()), Appearance::Light);
    assert_eq!(manager.current().id, DEFAULT_LIGHT);
    assert!(manager.error().is_some());
}

#[test]
fn watcher_reports_toml_changes() {
    let dir = tempfile::tempdir().unwrap();
    let themes = dir.path().join("themes"); // créé par le watcher
    let (tx, rx) = mpsc::channel();
    let _watcher = ThemeWatcher::spawn(&themes, move || {
        let _ = tx.send(());
    })
    .unwrap();

    std::fs::write(themes.join("notes.txt"), "ignoré").unwrap();
    std::fs::write(themes.join("mien.toml"), ACCENT_ONLY).unwrap();
    rx.recv_timeout(Duration::from_secs(10))
        .expect("le watcher aurait dû signaler le nouveau thème");
}

#[test]
fn background_defaults_and_validation() {
    let registry = ThemeRegistry::with_builtins();
    let dark = registry.resolve(DEFAULT_DARK).unwrap();
    assert_eq!(dark.background.kind, BackgroundKind::Gradient);
    assert_eq!(dark.background.dim, 0.0, "valeur par défaut");
    let light = registry.resolve(DEFAULT_LIGHT).unwrap();
    assert_eq!(light.background, dark.background, "hérité du thème sombre");
    assert_eq!(light.providers, dark.providers);

    let mut registry = ThemeRegistry::with_builtins();
    let src = format!("{ACCENT_ONLY}\n[background]\nkind = \"image\"\ndim = 4.0\n");
    registry.add(&src, Origin::User("x".into())).unwrap();
    assert_eq!(
        registry.resolve("mon-accent"),
        Err(ThemeError::Missing(vec!["background.file".into()]))
    );

    let mut registry = ThemeRegistry::with_builtins();
    let src =
        format!("{ACCENT_ONLY}\n[background]\nkind = \"image\"\nfile = \"plage.jpg\"\ndim = 4.0\n");
    registry.add(&src, Origin::User("x".into())).unwrap();
    let bg = registry.resolve("mon-accent").unwrap().background;
    assert_eq!(bg.dim, 1.0, "borné entre 0 et 1");
    assert_eq!(bg.file.as_deref(), Some("plage.jpg"));
}
