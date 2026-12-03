//! `web` : compile le spike web (`crates/app-web`) et prépare `crates/app-web/www/pkg`.
//! Remplace `crates/app-web/build.ps1`.

use std::env;
use std::process::{Command, ExitCode};

use crate::{cargo, root, root_command, run, target_dir};

/// `getrandom` n'a pas de source d'aléa par défaut en wasm : `mixtape-share` (clés ed25519)
/// a besoin de `crypto.getRandomValues`. Même valeur que la CI (`.github/workflows/ci.yml`).
const WASM_CFG: &str = r#"--cfg getrandom_backend="wasm_js""#;
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WASM_FILE: &str = "mixtape_app_web.wasm";
/// Doit correspondre à la version de la crate `wasm-bindgen` du Cargo.lock.
const WASM_BINDGEN_VERSION: &str = "0.2.130";

const HELP: &str = "\
Usage : cargo run -p xtask -- web [--release]

Compile crates/app-web en wasm32-unknown-unknown puis lance wasm-bindgen
vers crates/app-web/www/pkg.
Prérequis : rustup target add wasm32-unknown-unknown ;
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
            autre => return Err(format!("option inconnue pour `web` : {autre}")),
        }
    }

    // Vérifié avant de compiler : un build de dix minutes qui échoue à la fin est pénible.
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

    println!("OK : cd crates/app-web/www && python -m http.server 8080");
    Ok(ExitCode::SUCCESS)
}

/// Message clair si `wasm-bindgen` n'est pas dans le PATH.
fn check_wasm_bindgen() -> Result<(), String> {
    let installe = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    if installe {
        Ok(())
    } else {
        Err(format!(
            "wasm-bindgen introuvable dans le PATH. Installer avec :\n  \
             cargo install wasm-bindgen-cli --version {WASM_BINDGEN_VERSION}"
        ))
    }
}
