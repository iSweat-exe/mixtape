//! UI fonts: Inter and JetBrains Mono (OFL license), embedded in the binary. An
//! extra fonts directory can be added on top.

use std::borrow::Cow;
use std::path::Path;

use gpui::App;

/// Loads the `.ttf` and `.otf` files of a directory. Returns the number of files loaded.
pub fn load_dir(
    dir: &Path,
    cx: &App,
) -> Result<usize, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut fonts: Vec<Cow<'static, [u8]>> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_font = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"));
        if is_font {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            fonts.push(Cow::Owned(bytes));
        }
    }
    let count = fonts.len();
    if count > 0 {
        cx.text_system().add_fonts(fonts).map_err(|e| e.to_string())?;
    }
    Ok(count)
}

/// Fonts shipped with the application.
const EMBEDDED: &[&[u8]] = &[
    include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-Bold.ttf"),
    include_bytes!("../../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/JetBrainsMono-Medium.ttf"),
];

/// Loads the embedded fonts. Returns their count.
pub fn load_embedded(cx: &App) -> Result<usize, String> {
    cx.text_system()
        .add_fonts(EMBEDDED.iter().map(|b| Cow::Borrowed(*b)).collect())
        .map_err(|e| e.to_string())?;
    Ok(EMBEDDED.len())
}
