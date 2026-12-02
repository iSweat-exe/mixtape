//! Installeur de Mixtape : moteur (sans GPUI, testable seul) et outils de publication.
//!
//! - [`payload`] : le zip signé accolé à l'exécutable ;
//! - [`engine`] : installation, désinstallation, retour arrière ;
//! - [`flow`] : écrans, transitions, nature de l'installation, arguments ;
//! - [`paths`] : choix et validation du dossier, espace disque, tailles ;
//! - [`i18n`] : textes de l'installeur (français, anglais, portugais, espagnol, russe) ;
//! - [`release_feed`] : génération du flux de mises à jour à partir des releases GitHub.
//!
//! Les noms et chemins de l'application viennent de [`mixtape_core::layout`], la
//! source de vérité commune avec l'application.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod engine;
pub mod flow;
pub mod headless;
pub mod i18n;
pub mod paths;
pub mod payload;
pub mod release_feed;

/// Version de cet installeur : celle de l'application qu'il porte (SemVer, canal compris).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
