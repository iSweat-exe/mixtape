//! Partage P2P sans serveur, côté transport : le nœud iroh, la diffusion gossip, la
//! session d'écoute et le service avec son propre runtime.
//!
//! Le modèle (clés, rôles, invitations, documents Loro, amis, droits d'écoute) est dans
//! `mixtape-share`, portable et sans réseau ; il est réexporté ici en bloc, de sorte
//! qu'un client du transport n'a qu'un seul crate à connaître. Ceux qui n'ont besoin
//! que du modèle (`mixtape-userdata`, un futur client web) dépendent de `mixtape-share`
//! directement et ne tirent ni `iroh` ni `tokio`.
//!
//! Ici :
//!
//! - [`node`] : le transport iroh, le rattrapage par vecteurs de version et le diagnostic ;
//! - `session` : l'écoute synchronisée sur iroh-gossip ;
//! - [`Service`] : le nœud avec son runtime, pour une application sans tokio.

mod listening;
mod network;

pub use mixtape_share::*;
pub use network::node;

use listening::session;
use network::service;

pub use node::{Event, JournalEntry, JournalKind, NetDiagnostics, Node, PeerStatus};
pub use service::Service;

pub(crate) use mixtape_core::now_ms;
