//! L'application Mixtape, sans point d'entrée : l'état, les écrans, la barre de
//! lecture, les dialogues et l'atelier des composants.
//!
//! Ce crate est la partie de l'application qu'un navigateur partagera avec le
//! bureau. Le binaire natif (`crates/app-desktop`) n'y ajoute que ce qui n'a de sens que sur
//! un poste : arguments de la ligne de commande, journal sur disque, sous-processus
//! de connexion. Il l'appelle par [`launch`].
//!
//! ```text
//! mixtape (bin, bureau)      web (wasm)
//!        │  └─ mixtape-desktop     │
//!        └──────────┬──────────────┘
//!               mixtape-app        ← ici : écrans et état
//!        ┌────────┬─┴──────┬─────────────┐
//!   mixtape-userdata  mixtape-lyrics  mixtape-ui  providers, audio, sync
//! ```
//!
//! # Organisation
//!
//! - `shell` : la fenêtre (`AppShell`), ses écrans, ses surcouches, le P2P ;
//! - `views` : dialogues et lecteur plein écran, partagés avec l'atelier ;
//! - `dev` : l'atelier des composants (`mixtape --atelier`) ;
//! - `demo` : contenus d'exemple de la maquette ;
//! - `native` : la couture vers `mixtape-desktop`.
#![allow(
    clippy::too_many_lines,
    reason = "le rendu GPUI est une suite déclarative d'éléments : la longueur d'une vue ne mesure pas sa complexité"
)]

mod demo;
mod dev;
mod native;
mod providers;
mod shell;
mod views;

pub mod launch;

// Raccourcis de chemin : le code de l'interface écrit `crate::settings`,
// `crate::lyrics`… quelle que soit la crate qui porte le module.
pub(crate) use dev::{atelier, atelier_gallery};
pub(crate) use mixtape_userdata::{artwork, avatars, library, likes, resume, settings};
pub(crate) use mixtape_lyrics as lyrics;
pub(crate) use native::{discord, notify, update};
pub(crate) use views::{dialogs, fullscreen};
