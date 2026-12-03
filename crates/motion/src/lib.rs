//! Motion: a single source for the app and the installer.
//!
//! - `curves`: easing curves, `Tween`, staggering. Pure functions, tested.
//! - `widgets`: hookup to GPUI (`tween`, `fade`, `rise`) and shared durations (`dur`).
//!   With "Reduce motion" (`App::reduce_motion`), `tween` jumps to its target; `fade` and
//!   `rise` keep a fade of `dur::SOFT`, without movement.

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
