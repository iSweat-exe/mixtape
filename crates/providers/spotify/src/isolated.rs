//! Connexion de librespot dans un **processus à part**.
//!
//! librespot 0.8 arrête le processus entier (`exit(1)`, « librespot does not
//! support "free" accounts ») dès qu'il apprend que le compte n'est pas Premium.
//! Dans la connexion officielle, l'API Web a déjà dit si le compte est Premium
//! avant d'appeler librespot ; dans la connexion non officielle, il n'y a pas
//! d'API Web, et un compte gratuit fermerait toute l'application.
//!
//! La connexion se fait donc dans un sous-processus (`mixtape --spotify-login`,
//! voir [`run_child`]). S'il disparaît sans rien dire, c'est que librespot a
//! refusé un compte gratuit.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mixtape_provider::{Error, Result};

use crate::{PlaybackCredentials, PlaybackOutcome, PlaybackStatus, playback};

/// Argument qui lance le processus enfant.
pub const LOGIN_ARG: &str = "--spotify-login";

const CREDENTIALS_PREFIX: &str = "MIXTAPE-SPOTIFY-CREDENTIALS ";
const ERROR_PREFIX: &str = "MIXTAPE-SPOTIFY-ERROR ";
const FREE_ACCOUNT: &str = "MIXTAPE-SPOTIFY-FREE";

/// Ce que l'enfant a répondu sur sa sortie standard.
#[derive(Debug, PartialEq, Eq)]
enum Reply {
    Credentials(String),
    Error(String),
    FreeAccount,
    /// Rien : le processus s'est arrêté seul.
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

/// Côté enfant : connecte librespot et écrit le résultat sur la sortie standard.
/// À appeler quand l'application est lancée avec [`LOGIN_ARG`].
#[allow(clippy::print_stdout)]
pub fn run_child() {
    let cancel = AtomicBool::new(false);
    let result = playback::runtime().and_then(|rt| playback::login(&rt, &cancel));
    let line = match result {
        Ok(login) if login.premium == Some(false) => FREE_ACCOUNT.to_owned(),
        Ok(login) => format!("{CREDENTIALS_PREFIX}{}", login.credentials.0),
        Err(Error::PremiumRequired) => FREE_ACCOUNT.to_owned(),
        Err(e) => format!("{ERROR_PREFIX}{e}"),
    };
    println!("{line}");
}

/// Côté application : lance l'enfant et attend son résultat. Bloquant ;
/// `cancel` arrête l'attente et le processus.
pub(crate) fn login(cancel: &AtomicBool) -> Result<PlaybackOutcome> {
    let exe = std::env::current_exe().map_err(|e| Error::Other(e.to_string()))?;
    let mut child = Command::new(exe)
        .arg(LOGIN_ARG)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::Other(format!("connexion Spotify impossible : {e}")))?;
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
            return Err(Error::Other("annulé".into()));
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
        // Sortie sans un mot : librespot a refusé le compte et arrêté l'enfant.
        Reply::FreeAccount | Reply::Silent => Ok(PlaybackOutcome {
            credentials: None,
            playback: PlaybackStatus::PremiumRequired,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_childs_reply() {
        assert_eq!(
            parse_reply("bruit\nMIXTAPE-SPOTIFY-CREDENTIALS {\"a\":1}\n"),
            Reply::Credentials("{\"a\":1}".into())
        );
        assert_eq!(
            parse_reply("MIXTAPE-SPOTIFY-ERROR délai dépassé"),
            Reply::Error("délai dépassé".into())
        );
        assert_eq!(parse_reply("MIXTAPE-SPOTIFY-FREE\n"), Reply::FreeAccount);
        assert_eq!(parse_reply(""), Reply::Silent);
    }

    #[test]
    fn a_silent_child_means_a_free_account() {
        // librespot arrête le processus pour un compte gratuit : aucun identifiant,
        // seulement l'état « Premium requis ».
        let out = outcome(Reply::Silent).unwrap();
        assert!(out.credentials.is_none());
        assert_eq!(out.playback, PlaybackStatus::PremiumRequired);
        assert!(outcome(Reply::Error("x".into())).is_err());
    }
}
