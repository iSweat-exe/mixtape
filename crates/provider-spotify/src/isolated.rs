//! librespot sign-in in a **separate process**.
//!
//! librespot 0.8 stops the whole process (`exit(1)`, "librespot does not
//! support "free" accounts") as soon as it learns the account is not Premium.
//! In the official sign-in, the Web API has already said whether the account is
//! Premium before calling librespot; in the unofficial sign-in there is no Web API,
//! and a free account would close the whole application.
//!
//! The sign-in therefore happens in a subprocess (`mixtape --spotify-login`,
//! see [`run_child`]). If it disappears without a word, librespot refused a free account.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mixtape_provider::{Error, Result};

use crate::{PlaybackCredentials, PlaybackOutcome, PlaybackStatus, playback};

/// Argument that launches the child process.
pub const LOGIN_ARG: &str = "--spotify-login";

const CREDENTIALS_PREFIX: &str = "MIXTAPE-SPOTIFY-CREDENTIALS ";
const ERROR_PREFIX: &str = "MIXTAPE-SPOTIFY-ERROR ";
const FREE_ACCOUNT: &str = "MIXTAPE-SPOTIFY-FREE";

/// What the child replied on its standard output.
#[derive(Debug, PartialEq, Eq)]
enum Reply {
    Credentials(String),
    Error(String),
    FreeAccount,
    /// Nothing: the process stopped on its own.
    Silent,
}

fn parse_reply(output: &str) -> Reply {
    for line in output.lines().map(str::trim) {
        if let Some(json) = line.strip_prefix(CREDENTIALS_PREFIX) {
            return Reply::Credentials(json.to_owned());
        }
        if let Some(message) = line.strip_prefix(ERROR_PREFIX) {
            return Reply::Error(message.to_owned());
        }
        if line == FREE_ACCOUNT {
            return Reply::FreeAccount;
        }
    }
    Reply::Silent
}

/// Child side: signs librespot in and writes the result to standard output.
/// To be called when the application is launched with [`LOGIN_ARG`].
#[allow(clippy::print_stdout)]
pub fn run_child() {
    let cancel = AtomicBool::new(false);
    let open = |url: &str| open::that_detached(url).map_err(|e| e.to_string());
    let result = playback::runtime().and_then(|rt| playback::login(&rt, &cancel, &open));
    let line = match result {
        Ok(login) if login.premium == Some(false) => FREE_ACCOUNT.to_owned(),
        Ok(login) => format!("{CREDENTIALS_PREFIX}{}", login.credentials.0),
        Err(Error::PremiumRequired) => FREE_ACCOUNT.to_owned(),
        Err(e) => format!("{ERROR_PREFIX}{e}"),
    };
    println!("{line}");
}

/// Application side: launches the child and waits for its result. Blocking;
/// `cancel` stops the wait and the process.
pub(crate) fn login(cancel: &AtomicBool) -> Result<PlaybackOutcome> {
    let exe = std::env::current_exe().map_err(|e| Error::Other(e.to_string()))?;
    let mut child = Command::new(exe)
        .arg(LOGIN_ARG)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::Other(format!("could not start Spotify sign-in: {e}")))?;
    let mut stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(out) = stdout.as_mut() {
            let _ = out.read_to_string(&mut text);
        }
        text
    });
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Other("cancelled".into()));
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(Error::Other(e.to_string())),
        }
    }
    let output = reader.join().unwrap_or_default();
    outcome(parse_reply(&output))
}

fn outcome(reply: Reply) -> Result<PlaybackOutcome> {
    match reply {
        Reply::Credentials(json) => Ok(PlaybackOutcome {
            credentials: Some(PlaybackCredentials(json)),
            playback: PlaybackStatus::Ready,
        }),
        Reply::Error(message) => Err(Error::Other(message)),
        // Output without a word: librespot refused the account and stopped the child.
        Reply::FreeAccount | Reply::Silent => {
            Ok(PlaybackOutcome { credentials: None, playback: PlaybackStatus::PremiumRequired })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_childs_reply() {
        assert_eq!(
            parse_reply("noise\nMIXTAPE-SPOTIFY-CREDENTIALS {\"a\":1}\n"),
            Reply::Credentials("{\"a\":1}".into())
        );
        assert_eq!(
            parse_reply("MIXTAPE-SPOTIFY-ERROR sign-in timed out"),
            Reply::Error("sign-in timed out".into())
        );
        assert_eq!(parse_reply("MIXTAPE-SPOTIFY-FREE\n"), Reply::FreeAccount);
        assert_eq!(parse_reply(""), Reply::Silent);
    }

    #[test]
    fn a_silent_child_means_a_free_account() {
        // librespot stops the process for a free account: no credentials,
        // only the "Premium required" state.
        let out = outcome(Reply::Silent).unwrap();
        assert!(out.credentials.is_none());
        assert_eq!(out.playback, PlaybackStatus::PremiumRequired);
        assert!(outcome(Reply::Error("x".into())).is_err());
    }
}
