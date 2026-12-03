//! Données de l'utilisateur sur l'appareil : réglages, reprise de lecture, titres
//! aimés, bibliothèque locale, avatars, pochettes.
//!
//! Ce crate ne dessine rien et ne connaît aucun service musical : les identifiants
//! des providers sont assemblés côté interface (`mixtape-app`, `credentials`).
//!
//! # Où en est la portabilité web
//!
//! Seul [`resume`] passe déjà par `mixtape-platform` (`Storage`), donc par
//! `localStorage` dans le navigateur. Les autres modules lisent encore le disque
//! (`std::fs`) et, pour [`artwork`], le réseau (`ureq`) : c'est la liste exacte de ce
//! qu'il reste à migrer vers `Storage` et `Http` (voir `crates/app-web/README.md`).
//! Il dépend de `mixtape-share` (types `Track`, `PublicKey`, réglages réseau), le
//! modèle portable du partage, et non du transport `iroh` de `mixtape-p2p`.

pub mod artwork;
pub mod avatars;
pub mod library;
pub mod likes;
pub mod resume;
pub mod settings;
