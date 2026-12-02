// Fenêtre graphique, sans console, en version publiée. En développement la
// console reste ouverte (les erreurs d'arguments s'y affichent).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

// Même alias que `mixtape-ui` : les macros de GPUI résolvent leurs chemins par `gpui::`.
extern crate gpui_kit as gpui;

mod ui;

use std::process::ExitCode;

use mixtape_installer::flow::{Args, Display};
use mixtape_installer::headless;

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            usage_error(&message);
            return ExitCode::from(2);
        }
    };
    if args.display == Display::Silent {
        let code = headless::run(&args, headless::real_env(&args));
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    ui::run(args);
    ExitCode::SUCCESS
}

#[allow(clippy::print_stderr)]
fn usage_error(message: &str) {
    eprintln!("mixtape-setup : {message}");
    eprintln!(
        "options : --uninstall  --silent (/S)  --passive (/P)  --dir <dossier>  --lang <langue>"
    );
}
