//! Mouvement : une seule source pour l'app et l'installeur.
//!
//! - `curves` : courbes d'accélération, `Tween`, échelonnage. Fonctions pures, testées.
//! - `widgets` : branchement sur GPUI (`tween`, `fade`, `rise`) et durées communes
//!   (`dur`). Avec « Réduire les animations » (`App::reduce_motion`), `tween` saute à
//!   sa cible ; `fade` et `rise` gardent un fondu de `dur::SOFT`, sans déplacement.

extern crate gpui_kit as gpui;

mod curves;
mod widgets;

pub use curves::{
    Spring, Tween, approach, out_back, out_back_soft, out_cubic, out_quint, shake, staggered,
};
pub use widgets::{
    Interact, MAX_STAGGER, RiseSpec, Slot, dur, enter, enter_page, fade, interact, lerp_color,
    ripple_click, ripple_clicks, ripple_ring, rise, rise_on, rise_with, spring, spring_full, tween,
};
