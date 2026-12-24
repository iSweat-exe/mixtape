use std::path::Path;

fn main() {
    // Tauri embeds `ui/dist` at compile time. So that `cargo clippy` and `cargo test` work
    // without Node.js, an explanation stands in until the interface is built.
    let index = Path::new("ui/dist/index.html");
    if !index.exists() {
        let page = "<p>Interface not built. Run: npm --prefix crates/app-tauri/ui run build</p>";
        let _ = std::fs::create_dir_all("ui/dist");
        let _ = std::fs::write(index, page);
    }
    tauri_build::build();
}
