//! Lends the phone's web view to the engine, which reads some YouTube addresses with it.

use std::fmt;

use tauri::AppHandle;

pub struct Page(pub AppHandle);

impl fmt::Debug for Page {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str("Page(..)")
    }
}

impl mixtape_engine::ScriptRunner for Page {
    fn run(
        &self,
        script: &str,
        input: &str,
    ) -> Result<String, String> {
        tauri_plugin_media_controls::run_script(&self.0, script, input)
    }
}
