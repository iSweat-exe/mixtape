//! Transport iroh : nœud, service avec son propre runtime, et les méthodes du nœud
//! qui branchent le modèle de `mixtape-share` sur les connexions.

mod activity_feed;
mod config;
pub mod node;
mod presence;
pub(crate) mod service;
