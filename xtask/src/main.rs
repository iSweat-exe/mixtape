//! Tâches de développement de Mixtape : `cargo run -p xtask -- <commande>`.
//!
//! Remplace les scripts PowerShell (`crates/app-web/build.ps1`,
//! `scripts/build-installer.ps1`) par un outil portable (Linux, macOS, Windows).
//! Aucun shell n'est lancé : les commandes passent par `std::process::Command`.

// Outil en ligne de commande : écrire sur la sortie est sa fonction.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod installer;
mod layers;
mod web;

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "\
Usage : cargo run -p xtask -- <commande>

Commandes :
  web [--release]          Compile le spike web (crates/app-web) en WebAssembly
                           et prépare crates/app-web/www/pkg.
                           Prérequis : rustup target add wasm32-unknown-unknown ;
                           cargo install wasm-bindgen-cli --version 0.2.130
  installer [--out-dir D]  Construit l'installeur Windows (D/Mixtape_<version>_x64-setup.exe,
                           D = dist par défaut). Signé si MIXTAPE_SIGNING_KEY est défini
                           (64 caractères hexadécimaux).
  check-layers             Contrôle les couches de dépendances entre crates.
                           Code de sortie 1 s'il y a des violations.
  analyze                  Non porté : utiliser scripts/analyze.ps1 (Windows) pour le moment.
  help                     Affiche cette aide.
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None | Some("help" | "-h" | "--help") => {
            print!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        Some("web") => web::run_cmd(&args[1..]),
        Some("installer") => installer::run_cmd(&args[1..]),
        Some("check-layers") => layers::run(),
        Some("analyze") => {
            println!("utiliser scripts/analyze.ps1 (Windows) pour le moment");
            Ok(ExitCode::SUCCESS)
        }
        Some(autre) => Err(format!("commande inconnue : {autre}\n\n{HELP}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::FAILURE
        }
    }
}

/// Racine du workspace (le dossier qui contient `xtask/`).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Dossier de sortie de cargo : `CARGO_TARGET_DIR` s'il est défini, sinon `target/`.
fn target_dir() -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), |dir| root().join(dir))
}

/// Binaire cargo à utiliser (celui qui a lancé xtask, sinon `cargo` du PATH).
fn cargo() -> OsString {
    env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// Commande lancée depuis la racine du workspace.
fn root_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root());
    command
}

/// Lance une commande en affichant sa ligne ; échoue si elle échoue.
fn run(command: &mut Command) -> Result<(), String> {
    let line = describe(command);
    println!("$ {line}");
    let status = command.status().map_err(|e| format!("impossible de lancer `{line}` : {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("échec ({status}) : {line}")) }
}

/// Ligne de commande lisible, pour les messages.
fn describe(command: &Command) -> String {
    let mut line = command.get_program().to_string_lossy().into_owned();
    for arg in command.get_args() {
        line.push(' ');
        line.push_str(&arg.to_string_lossy());
    }
    line
}
