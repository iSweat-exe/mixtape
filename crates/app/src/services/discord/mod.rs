//! Discord Rich Presence : montre sur le profil Discord ce qu'on écoute.
//!
//! Aucun SDK : on parle le protocole IPC de Discord (tube nommé ou socket locale),
//! sans compte ni jeton. Le client Discord de l'utilisateur fait le reste.
//!
//! - [`compose`] : piste en cours + choix de l'utilisateur → [`Activity`] (pure, testée) ;
//! - `wire` : trames et commande `SET_ACTIVITY` ;
//! - `transport` : trouver le tube ou la socket de Discord ;
//! - `worker` : le fil qui se connecte, se reconnecte et espace les mises à jour.
//!
//! L'identifiant de l'application Discord (portail développeurs) est fixé à la
//! compilation par la variable d'environnement `MIXTAPE_DISCORD_APP_ID`. Les images
//! `mixtape`, `pause`, `spotify`, `ytmusic`, `soundcloud`… s'y déclarent dans
//! « Rich Presence › Art Assets ».

mod activity;
mod compose;
mod transport;
mod wire;
mod worker;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) use activity::Activity;
pub(crate) use compose::{Facts, Texts, compose};
use worker::{Shared, lock};

const APPLICATION_ID: Option<&str> = option_env!("MIXTAPE_DISCORD_APP_ID");

/// Poignée vers le fil Discord. Sans identifiant d'application, elle ne fait rien.
#[derive(Debug)]
pub(crate) struct Presence {
    shared: Option<Arc<Shared>>,
}

impl Presence {
    pub fn start() -> Self {
        // Compilation d'abord ; la variable d'environnement sert au développement.
        let runtime = std::env::var("MIXTAPE_DISCORD_APP_ID").ok();
        // Un secret absent donne une variable vide à la compilation : on l'ignore.
        let compiled = APPLICATION_ID.filter(|id| !id.trim().is_empty());
        Self::with_application_id(compiled.or(runtime.as_deref()))
    }

    fn with_application_id(id: Option<&str>) -> Self {
        let valid = id
            .map(str::trim)
            .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
        let Some(id) = valid else {
            tracing::info!(
                "Discord RPC désactivé : pas d'identifiant d'application à la compilation"
            );
            return Self { shared: None };
        };
        let shared = Arc::new(Shared::new());
        let (worker, id) = (shared.clone(), id.to_owned());
        let spawned = std::thread::Builder::new()
            .name("mixtape-discord".into())
            .spawn(move || worker::run(&worker, &id));
        match spawned {
            Ok(_) => Self { shared: Some(shared) },
            Err(e) => {
                tracing::warn!("Discord RPC : fil impossible à lancer : {e}");
                Self { shared: None }
            }
        }
    }

    /// Un identifiant d'application est-il configuré ?
    pub fn available(&self) -> bool {
        self.shared.is_some()
    }

    /// Dépose l'activité à montrer (`None` : rien). Sans effet si elle s'affiche déjà
    /// pareil : appelable à chaque battement.
    pub fn set(
        &self,
        activity: Option<Activity>,
    ) {
        let Some(shared) = &self.shared else {
            return;
        };
        if lock(&shared.state).set(activity, Instant::now()) {
            shared.wake.notify_all();
        }
    }

    /// Efface l'activité et ferme la connexion, sans attendre plus que `timeout`.
    pub fn shutdown(
        &self,
        timeout: Duration,
    ) {
        let Some(shared) = &self.shared else {
            return;
        };
        let deadline = Instant::now() + timeout;
        let mut state = lock(&shared.state);
        state.stop = true;
        shared.wake.notify_all();
        while !state.stopped {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = shared
                .wake
                .wait_timeout(state, left)
                .map_or_else(|e| e.into_inner().0, |(guard, _)| guard);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn without_a_valid_application_id_it_stays_inert() {
        for id in [None, Some(""), Some("  "), Some("abc"), Some("12 34")] {
            let presence = Presence::with_application_id(id);
            assert!(!presence.available(), "{id:?}");
            // Aucun effet, aucune panique.
            presence.set(None);
            presence.shutdown(Duration::from_millis(10));
        }
    }
}
