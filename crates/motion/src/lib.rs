//! Mouvement : une seule source pour l'app et l'installeur.
//!
//! - `curves` : courbes d'accélération, `Tween`, échelonnage. Fonctions pures, testées.
//! - `widgets` : branchement sur GPUI (`tween`, `rise`). Avec « Réduire les
//!   animations » (`App::reduce_motion`), les valeurs sautent à leur cible et les
//!   entrées sont immédiates.

extern crate gpui_kit as gpui;

mod curves;
mod widgets;

pub use curves::{Tween, approach, out_back, out_cubic, out_quint, shake, staggered};
pub use widgets::{rise, tween};
