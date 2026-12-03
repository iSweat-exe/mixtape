//! Composants du design system. Mesures reprises de l'« Atelier des composants »
//! de la maquette ; les couleurs viennent toutes du thème courant.

mod common;
mod feedback;
mod inputs;
mod media;

use common::{focus, icon};
use feedback::{badge, banner, empty_state, toast, tone};
use inputs::{
    button, controls, icon_button, menu, play_toggle, slider, surface, switch, text_field,
};
use media::{ambient, avatar, cover, equalizer, logo, track_row};

pub use ambient::Ambient;
pub use avatar::{Avatar, AvatarSize, Peer, PresenceStack};
pub use badge::{Badge, BadgeSize};
pub use banner::Banner;
pub use button::{Button, ButtonSize, ButtonVariant, IconPosition};
pub use controls::{
    Chip, DialogFrame, OptionCard, Segmented, Tabs, checkbox, dialog_surface, radio, select_box,
};
pub use cover::Cover;
pub use empty_state::EmptyState;
pub use equalizer::Equalizer;
pub use icon::Icon;
pub use icon_button::IconButton;
pub use logo::Logo;
pub use menu::{Menu, MenuItem, menu_surface};
pub use play_toggle::PlayToggle;
pub use slider::Slider;
pub use surface::Surface;
pub use switch::{Switch, SwitchSize};
pub use text_field::{FieldSize, TextField};
pub use toast::Toast;
pub use tone::Tone;
pub use track_row::{TrackRow, TrackState};

/// État visuel imposé, pour montrer tous les états côte à côte (atelier).
/// En usage normal on le laisse à `None` : GPUI gère survol et appui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcedState {
    Rest,
    Hover,
    Pressed,
    Focus,
    Disabled,
    Loading,
}

/// Formate une durée en `m:ss` ou `h:mm:ss`, comme dans la maquette.
pub fn format_duration(ms: u64) -> String {
    let total = (ms + 500) / 1000;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::format_duration;

    #[test]
    fn durations() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(224_000), "3:44");
        assert_eq!(format_duration(59_600), "1:00");
        assert_eq!(format_duration(3_723_000), "1:02:03");
    }
}
