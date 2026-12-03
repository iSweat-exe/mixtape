//! Le crate ui ne contient aucun texte d'interface en dur : tout passe par les
//! traductions (`t!`) ou vient de l'application. Ce test lit les sources et
//! refuse une chaîne littérale contenant des lettres passée à un élément affiché
//! (`.child("…")`, `.label("…")`, `Badge::new("…")`…). Lancé par la CI.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

/// Appels dont l'argument s'affiche à l'écran.
const SINKS: &[&str] = &[
    ".child(\"",
    ".label(\"",
    ".title(\"",
    ".subtitle(\"",
    ".description(\"",
    ".placeholder(\"",
    ".tooltip(\"",
    ".detail(\"",
    ".body(\"",
    "Badge::new(\"",
    "Button::new_label(\"",
];

fn rs_files(
    dir: &Path,
    out: &mut Vec<std::path::PathBuf>,
) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Texte de la chaîne littérale qui suit `at` dans `line`.
fn literal(
    line: &str,
    at: usize,
) -> &str {
    let rest = &line[at..];
    rest.split('"').next().unwrap_or_default()
}

#[test]
fn ui_crate_has_no_hardcoded_text() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rs_files(&src, &mut files);
    let mut found = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        // Les tests unitaires peuvent utiliser des exemples en dur.
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        for (n, line) in code.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            for sink in SINKS {
                let mut from = 0;
                while let Some(i) = line[from..].find(sink) {
                    let start = from + i + sink.len();
                    let lit = literal(line, start);
                    if lit.chars().any(char::is_alphabetic) {
                        found.push(format!(
                            "{}:{} : « {lit} »",
                            f.strip_prefix(&src).unwrap_or(&f).display(),
                            n + 1
                        ));
                    }
                    from = start;
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "textes en dur dans le crate ui (passer par t!) :\n{}",
        found.join("\n")
    );
}
