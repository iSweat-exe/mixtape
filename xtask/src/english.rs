//! `check-english`: the repository is written in English, so accented Latin letters must not
//! appear in tracked text files (code, comments, docs, manifests, workflows).
//!
//! The UI translations are JSON files, which are not checked. A few files keep accents on purpose (Unicode test data, expected output of
//! non-English locales, accent folding tables, keywords of external services): they are
//! listed in [`ALLOWED`] with the reason. In those files only comments are checked.

use std::path::Path;
use std::process::ExitCode;

use crate::root_command;

/// Extensions of the checked files.
const EXTENSIONS: &[&str] = &["rs", "md", "toml", "yml", "yaml", "html", "ps1"];

/// Files that keep accented letters on purpose.
const ALLOWED: &[(&str, &str)] = &[
    ("crates/desktop/src/discord/activity.rs", "Unicode truncation test data"),
    ("crates/lyrics/src/lib.rs", "real artist names in a parsing test"),
    ("crates/lyrics/src/lrc.rs", "Unicode parsing test data"),
    ("crates/lyrics/src/net/http.rs", "URL-encoding test data"),
    ("crates/platform/src/http.rs", "URL-encoding and Unicode test data"),
    ("crates/platform/src/native/http.rs", "URL-encoding test data"),
    ("crates/platform/src/storage.rs", "Unicode file name test"),
    ("crates/provider-soundcloud/src/util.rs", "UTF-8 percent-encoding test"),
    ("crates/provider-soundcloud/tests/mock_api.rs", "search query with an accent"),
    ("crates/provider-ytmusic/src/parse.rs", "localized labels returned by YouTube Music"),
    ("crates/provider/src/matching.rs", "accent folding table and its tests"),
    ("crates/share/tests/formats.rs", "Unicode round-trip test data"),
    ("crates/userdata/src/settings.rs", "Unicode truncation test data"),
    ("xtask/src/feed.rs", "Unicode truncation test data"),
];

pub fn run() -> Result<ExitCode, String> {
    let listing = root_command("git")
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| format!("could not run git ls-files: {e}"))?;
    if !listing.status.success() {
        return Err("git ls-files failed".into());
    }

    let mut violations = Vec::new();
    let mut checked = 0usize;
    for path in String::from_utf8_lossy(&listing.stdout).split('\0').filter(|p| !p.is_empty()) {
        let extension = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("");
        if !EXTENSIONS.contains(&extension) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(crate::root().join(path)) else { continue };
        checked += 1;
        let allowed = ALLOWED.iter().any(|(file, _)| *file == path);
        for (index, line) in text.lines().enumerate() {
            if has_accent(line, allowed) {
                violations.push(format!("{path}:{}: {}", index + 1, line.trim()));
            }
        }
    }

    if violations.is_empty() {
        println!("English only: OK ({checked} files checked).");
        return Ok(ExitCode::SUCCESS);
    }
    println!("Accented letters found ({}):", violations.len());
    for violation in &violations {
        println!("- {violation}");
    }
    println!(
        "\nTranslate the text to English. For intentional test data, add the file to \
         ALLOWED in xtask/src/english.rs with the reason."
    );
    Ok(ExitCode::FAILURE)
}

/// An accented Latin letter (Latin-1 Supplement and Latin Extended-A).
fn is_accented(c: char) -> bool {
    matches!(c, '\u{C0}'..='\u{17F}') && c.is_alphabetic()
}

/// In an allowed file only comments are checked, and text between quotes or backticks is
/// ignored because it quotes the intentional data.
fn has_accent(
    line: &str,
    allowed_file: bool,
) -> bool {
    if !allowed_file {
        return line.chars().any(is_accented);
    }
    if !line.trim_start().starts_with("//") {
        return false;
    }
    let mut quoted = false;
    for c in line.chars() {
        if c == '"' || c == '`' {
            quoted = !quoted;
        } else if !quoted && is_accented(c) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_accents_everywhere_in_regular_files() {
        assert!(has_accent("let x = \"\u{e9}t\u{e9}\";", false));
        assert!(has_accent("// syst\u{e8}me", false));
        assert!(!has_accent("// plain ASCII … — « »", false));
    }

    #[test]
    fn only_checks_comments_outside_quotes_in_allowed_files() {
        assert!(!has_accent("let x = \"\u{e9}t\u{e9}\";", true));
        assert!(!has_accent("// checks \"\u{c9}\" uppercasing", true));
        assert!(has_accent("// text with an accent \u{e9}", true));
    }
}
