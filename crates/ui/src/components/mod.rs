//! Design system components. Measurements are taken from the mockup's "Component
//! Workshop"; all colors come from the current theme.

mod common;
mod feedback;
mod inputs;
mod media;

use common::{focus, icon};
use feedback::{badge, banner, empty_state, toast, tone};
use inputs::{
    button, controls, dropdown, icon_button, menu, play_toggle, slider, surface, switch,
    text_field, vslider,
};
use media::{ambient, art_card, avatar, cover, equalizer, logo, track_row};

pub use ambient::Ambient;
pub use art_card::{ArtCard, ArtCardFooter, ArtCardKind};
pub use avatar::{Avatar, AvatarSize, Peer, PresenceStack};
pub use badge::{Badge, BadgeSize};
pub use banner::Banner;
pub use button::{Button, ButtonSize, ButtonVariant, IconPosition};
pub use controls::{
    Chip, DialogFrame, OptionCard, Segmented, Tabs, checkbox, dialog_surface, radio, select_box,
};
pub use cover::Cover;
pub use dropdown::Dropdown;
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
pub use text_field::{FieldSize, SearchLauncher, TextField};
pub use toast::Toast;
pub use tone::Tone;
pub use track_row::{TrackRow, TrackState};
pub use vslider::VSlider;

/// Forced visual state, to show all states side by side (workshop). In normal use
/// leave it at `None`: GPUI handles hover and press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcedState {
    Rest,
    Hover,
    Pressed,
    Focus,
    Disabled,
    Loading,
}

/// Formats a duration as `m:ss` or `h:mm:ss`, as in the mockup.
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
