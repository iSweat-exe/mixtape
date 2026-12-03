// Release: graphical app, without a console window (logs go to a file, see `logging`).
// In development, the console stays open and shows the logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Desktop entry point. The app itself lives in `mixtape-app`; here, only what exists on a
//! desktop: the command line, the on-disk log and the login sub-processes.

mod logging;

use std::path::PathBuf;

use mixtape_app::launch::{self, Launch};
use mixtape_ui::gpui::{self};
use mixtape_ui::{Assets, InitOptions};

fn main() {
    // Google login sub-process: its own window (system webview), then the cookies on
    // standard output. See `mixtape_provider_ytmusic::login`.
    if std::env::args().any(|a| a == "--ytmusic-login") {
        let title = std::env::args()
            .skip_while(|a| a != "--title")
            .nth(1)
            .unwrap_or_else(|| "Mixtape".into());
        if let Some(cookies) = mixtape_provider_ytmusic::login::run_login_window(&title) {
            // Output read by the parent process: this is not a log.
            #[allow(clippy::print_stdout)]
            {
                println!("{}{}", mixtape_provider_ytmusic::login::OUTPUT_PREFIX, cookies.0);
            }
        }
        return;
    }
    // librespot login sub-process (unofficial Spotify): it can stop the process for a free
    // account, hence its isolation.
    if std::env::args().any(|a| a == mixtape_provider_spotify::LOGIN_ARG) {
        mixtape_provider_spotify::run_login_child();
        return;
    }
    logging::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--profile <id>`: the value is not a file to open.
    let profile_at = args.iter().position(|a| a == launch::PROFILE_ARG);
    let launch = Launch {
        // `mixtape --workshop` opens the component workshop instead of the app.
        workshop: args.iter().any(|a| a == "--workshop"),
        // Invitation link opened by the system (`mixtape://join/…` scheme).
        invite: args.iter().find(|a| launch::is_invite_link(a)).cloned(),
        // The other arguments are files or folders to read ("Open with").
        files: args
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                !a.starts_with("--")
                    && !launch::is_invite_link(a)
                    && profile_at.is_none_or(|at| *i != at + 1)
            })
            .map(|(_, a)| PathBuf::from(a))
            .collect(),
        profile: profile_at.and_then(|at| args.get(at + 1)).cloned(),
        choose_profile: args.iter().any(|a| a == launch::CHOOSE_PROFILE_ARG),
    };
    let user_themes_dir = mixtape_core::layout::themes_dir();

    gpui::application().with_assets(Assets).run(move |cx| {
        gpui::init(cx);
        let report = mixtape_ui::init(
            InitOptions { user_themes_dir, fonts_dir: None, theme: Default::default() },
            cx,
        );
        if let Some(e) = report.fonts_error.as_ref().or(report.watch_error.as_ref()) {
            tracing::warn!("{e}");
        }

        if let Err(e) = launch::open_window(launch.clone(), cx) {
            tracing::error!("could not open the window: {e}");
            cx.quit();
            return;
        }

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
}
