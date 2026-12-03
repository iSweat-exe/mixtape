//! Mixtape development tasks: `cargo run -p xtask -- <command>`.
//!
//! Replaces the PowerShell scripts (`crates/app-web/build.ps1`,
//! `scripts/build-installer.ps1`) with a portable tool (Linux, macOS, Windows). No shell
//! is launched: commands go through `std::process::Command`.

// Command-line tool: writing to the output is its job.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod english;
mod installer;
mod layers;
mod web;

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "\
Usage: cargo run -p xtask -- <command>

Commands:
  web [--release]          Builds the web spike (crates/app-web) to WebAssembly
                           and prepares crates/app-web/www/pkg.
                           Requires: rustup target add wasm32-unknown-unknown;
                           cargo install wasm-bindgen-cli --version 0.2.130
  installer [--out-dir D]  Builds the Windows installer (D/Mixtape_<version>_x64-setup.exe,
                           D = dist by default). Signed if MIXTAPE_SIGNING_KEY is set
                           (64 hexadecimal characters).
  check-layers             Checks the dependency layers between crates.
                           Exit code 1 if there are violations.
  check-english            Checks that tracked text files contain no accented letters
                           (the UI translations in locales/ are excluded).
  analyze                  Not ported: use scripts/analyze.ps1 (Windows) for now.
  help                     Shows this help.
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
        Some("check-english") => english::run(),
        Some("analyze") => {
            println!("use scripts/analyze.ps1 (Windows) for now");
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => Err(format!("unknown command: {other}\n\n{HELP}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Workspace root (the folder containing `xtask/`).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Cargo output folder: `CARGO_TARGET_DIR` if set, otherwise `target/`.
fn target_dir() -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), |dir| root().join(dir))
}

/// Cargo binary to use (the one that launched xtask, otherwise `cargo` from the PATH).
fn cargo() -> OsString {
    env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// Command run from the workspace root.
fn root_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root());
    command
}

/// Runs a command, printing its line; fails if it fails.
fn run(command: &mut Command) -> Result<(), String> {
    let line = describe(command);
    println!("$ {line}");
    let status = command.status().map_err(|e| format!("could not run `{line}`: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("failed ({status}): {line}")) }
}

/// Readable command line, for messages.
fn describe(command: &Command) -> String {
    let mut line = command.get_program().to_string_lossy().into_owned();
    for arg in command.get_args() {
        line.push(' ');
        line.push_str(&arg.to_string_lossy());
    }
    line
}
