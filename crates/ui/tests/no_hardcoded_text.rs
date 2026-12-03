//! The ui crate contains no hard-coded interface text: everything goes through
//! translations (`t!`) or comes from the application. This test reads the sources
//! and rejects a string literal containing letters passed to a displayed element
//! (`.child("…")`, `.label("…")`, `Badge::new("…")`…). Run by CI.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

/// Calls whose argument is displayed on screen.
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

/// Text of the string literal that follows `at` in `line`.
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
        // Unit tests may use hard-coded examples.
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
                            "{}:{} : \"{lit}\"",
                            f.strip_prefix(&src).unwrap_or(&f).display(),
                            n + 1
                        ));
                    }
                    from = start;
                }
            }
        }
    }
    assert!(found.is_empty(), "hard-coded text in the ui crate (use t!):\n{}", found.join("\n"));
}
