//! `web`: builds the web spike (`crates/app-web`) and prepares `crates/app-web/www/pkg`.
//! Replaces `crates/app-web/build.ps1`.

use std::env;
use std::process::{Command, ExitCode};

use crate::{cargo, root, root_command, run, target_dir};

/// `getrandom` has no default randomness source on wasm: `mixtape-share` (ed25519 keys)
/// needs `crypto.getRandomValues`. Same value as CI (`.github/workflows/ci.yml`).
const WASM_CFG: &str = r#"--cfg getrandom_backend="wasm_js""#;
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WASM_FILE: &str = "mixtape_app_web.wasm";
/// Must match the `wasm-bindgen` crate version in Cargo.lock.
const WASM_BINDGEN_VERSION: &str = "0.2.130";

const HELP: &str = "\
Usage: cargo run -p xtask -- web [--release]

Builds crates/app-web for wasm32-unknown-unknown, then runs wasm-bindgen
into crates/app-web/www/pkg.
Requires: rustup target add wasm32-unknown-unknown;
          cargo install wasm-bindgen-cli --version 0.2.130
";

pub fn run_cmd(args: &[String]) -> Result<ExitCode, String> {
    let mut release = false;
    for arg in args {
        match arg.as_str() {
            "--release" => release = true,
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("unknown option for `web`: {other}")),
        }
    }

    // Checked before building: a ten-minute build that fails at the end is painful.
    check_wasm_bindgen()?;

    let profile = if release { "release" } else { "debug" };
    let rustflags = match env::var_os("RUSTFLAGS").map(|v| v.to_string_lossy().trim().to_owned()) {
        Some(existing) if !existing.is_empty() => format!("{existing} {WASM_CFG}"),
        _ => WASM_CFG.to_owned(),
    };

    let mut build = root_command(cargo());
    build.args(["build", "-p", "mixtape-app-web", "--target", WASM_TARGET]);
    if release {
        build.arg("--release");
    }
    build.env("RUSTFLAGS", &rustflags);
    run(&mut build)?;

    let wasm = target_dir().join(WASM_TARGET).join(profile).join(WASM_FILE);
    let out_dir = root().join("crates").join("app-web").join("www").join("pkg");
    run(root_command("wasm-bindgen")
        .args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(&out_dir)
        .arg(&wasm))?;

    println!("OK: cd crates/app-web/www && python -m http.server 8080");
    Ok(ExitCode::SUCCESS)
}

/// Clear message if `wasm-bindgen` is not in the PATH.
fn check_wasm_bindgen() -> Result<(), String> {
    let installed = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    if installed {
        Ok(())
    } else {
        Err(format!(
            "wasm-bindgen not found in the PATH. Install with:\n  \
             cargo install wasm-bindgen-cli --version {WASM_BINDGEN_VERSION}"
        ))
    }
}
