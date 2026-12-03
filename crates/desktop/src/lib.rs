//! Services propres au bureau : Discord Rich Presence, notifications du système,
//! mises à jour de l'application.
//!
//! Ils parlent à des tubes nommés, à D-Bus, à un processus d'installation : rien de
//! cela n'existe dans un navigateur. Tout le crate est donc vide en wasm, et
//! `mixtape-shell` ne le tire que sur le bureau (voir sa façade `native`). Le web
//! n'a pas d'équivalent de ces services ; il les remplace par des stubs.
#![cfg(not(target_family = "wasm"))]

pub mod discord;
pub mod notify;
pub mod update;
