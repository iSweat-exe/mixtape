//! Mixtape development tasks: `cargo run -p xtask -- <command>`.
//!
//! A portable tool (Linux, macOS, Windows): no shell is launched, commands go through
//! `std::process::Command`.

// Command-line tool: writing to the output is its job.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod english;
mod feed;
mod layers;
mod sign;

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "\
Usage: cargo run -p xtask -- <command>

Commands:
  feed --releases <releases.json> --out <update.json> [--legacy <latest.json>]
                           Writes the update feed from the response of
                           `gh api repos/<repo>/releases --paginate`.
  update-key <file>        Writes crates/desktop/update.pub from the secret key in <file>,
                           made if it does not exist. Keep it outside of the repository.
  sign-feed --key <file> --feed <update.json> --out <update.signed.json>
                           Signs the update feed: applications only believe the signed one.
  check-layers             Checks the dependency layers between crates.
                           Exit code 1 if there are violations.
  check-english            Checks that tracked text files contain no accented letters
                           (the UI translations are JSON files, not checked).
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
        Some("feed") => feed::run_cmd(&args[1..]),
        Some("update-key") => sign::key_cmd(&args[1..]),
        Some("sign-feed") => sign::feed_cmd(&args[1..]),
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
