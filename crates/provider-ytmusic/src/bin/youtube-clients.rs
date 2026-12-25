//! Signs the list of YouTube clients (`clients.json`) for publication.
//!
//! ```text
//! youtube-clients key           # the public key of MIXTAPE_CLIENTS_KEY, for clients.pub
//! youtube-clients sign <file>   # writes the signed list
//! ```
//!
//! `MIXTAPE_CLIENTS_KEY` is a 32-byte ed25519 seed in hexadecimal, known to the publisher
//! only (`openssl rand -hex 32`).

// Command-line tool: writing to the output is its job.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::process::ExitCode;

use mixtape_provider_ytmusic::{public_key, signed_list};

const KEY: &str = "MIXTAPE_CLIENTS_KEY";

fn run(args: &[String]) -> Result<(), String> {
    let seed = || std::env::var(KEY).map_err(|_| format!("{KEY} is not set"));
    match args {
        [command] if command == "key" => {
            println!("{}", public_key(&seed()?)?);
            Ok(())
        }
        [command, file] if command == "sign" => {
            std::fs::write(file, signed_list(&seed()?)?).map_err(|e| format!("{file}: {e}"))
        }
        _ => Err("usage: youtube-clients key | sign <file>".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
