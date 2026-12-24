//! Hands the Kotlin and Swift projects to the application that uses the plugin, and tells
//! iOS that it goes on playing in the background.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // No command is reachable from the interface: only Rust talks to the native side.
    tauri_plugin::Builder::new(&[]).android_path("android").ios_path("ios").build();
    // Only a Mac builds for iOS, and only there does this function exist.
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        tauri_plugin::mobile::update_info_plist(|plist| {
            let audio = plist::Value::String("audio".into());
            plist.insert("UIBackgroundModes".into(), plist::Value::Array(vec![audio]));
        })?;
    }
    Ok(())
}
