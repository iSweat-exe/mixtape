//! User data kept on the device: settings, resume position, liked tracks, local library,
//! avatars and artwork.
//!
//! This crate draws nothing and knows no music service: provider identifiers are
//! assembled by `mixtape-engine`.
//!
//! # Web portability status
//!
//! Only [`resume`] already goes through `mixtape-platform` (`Storage`), hence
//! `localStorage` in the browser. The other modules still read the disk (`std::fs`) and,
//! for [`artwork`], the network (`ureq`). That is the exact list left to migrate to
//! `Storage` and `Http`. The crate depends on
//! `mixtape-share` (types `Track`, `PublicKey`, network settings), the portable sharing
//! model, not on the `iroh` transport of `mixtape-p2p`.

pub mod artwork;
pub mod avatars;
pub mod backup;
pub mod cloud;
pub mod episodes;
pub mod history;
pub mod library;
pub mod likes;
pub mod own_devices;
pub mod podcasts;
pub mod profiles;
pub mod resume;
pub mod settings;
