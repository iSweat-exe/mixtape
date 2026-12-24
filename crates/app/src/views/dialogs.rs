//! Dialogs from the "Dialogs" mockups (new playlist, add, share, palette, audio
//! output, invitation, deletion, replacement, received theme, service connection,
//! update). Shared by the app and the workshop: every action goes through a single
//! callback, [`Emit`].

use std::rc::Rc;

use mixtape_theme::Color;
use mixtape_ui::components::{Button, ButtonVariant};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

mod palette;
mod playlists;
mod sharing;
mod system;

pub use palette::*;
pub use playlists::*;
pub use sharing::*;
pub use system::*;

/// What the user did in a dialog.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Close,
    /// Primary button.
    Confirm,
    /// Secondary button other than Cancel ("Skip track", "Try").
    Secondary,
    /// Choice of a numbered option (color, playlist, output, result…).
    Pick(usize),
    /// Checkbox checked or unchecked (numbered option).
    Toggle(usize),
    /// Boolean toggle specific to the dialog (shared, for everyone, Premium…).
    Set(bool),
    /// Copy this text to the clipboard.
    Copy(String),
    /// Remove the numbered member.
    Remove(usize),
    /// Invite the numbered friend (index in the friends list).
    Invite(usize),
}

pub type Emit = Rc<dyn Fn(Event, &mut Window, &mut App)>;

pub(crate) fn on(
    emit: &Emit,
    ev: Event,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let emit = emit.clone();
    move |_, window, cx| emit(ev.clone(), window, cx)
}

/// Colors offered for a new playlist.
pub const SWATCHES: [Color; 7] = [
    Color::rgb(0xF0, 0xA2, 0x3B),
    Color::rgb(0xE7, 0x7B, 0x6B),
    Color::rgb(0x8F, 0xB8, 0xA8),
    Color::rgb(0x9D, 0xB7, 0xD9),
    Color::rgb(0xB9, 0xA6, 0xE0),
    Color::rgb(0xE8, 0xC2, 0x5A),
    Color::rgb(0xC9, 0xA2, 0x7E),
];

/// Two initials of a name ("Road trip Bretagne" → "RB").
pub fn monogram(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let pick = match words.as_slice() {
        [] => return "?".into(),
        [one] => one.chars().take(2).collect::<String>(),
        [first, .., last] => {
            let mut s: String = first.chars().take(1).collect();
            s.extend(last.chars().take(1));
            s
        }
    };
    pick.to_uppercase()
}

fn label(
    text: String,
    cx: &App,
) -> Div {
    div()
        .text_size(px(13.0))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

fn cancel(emit: &Emit) -> Button {
    Button::new("dlg-cancel")
        .label(t!("dialog-cancel"))
        .variant(ButtonVariant::Secondary)
        .on_click(on(emit, Event::Close))
}

fn primary(
    id: &'static str,
    text: String,
    emit: &Emit,
) -> Button {
    Button::new(id).label(text).on_click(on(emit, Event::Confirm))
}

#[cfg(test)]
mod tests {
    use super::monogram;

    #[test]
    fn monograms() {
        assert_eq!(monogram("Road trip Bretagne"), "RB");
        assert_eq!(monogram("evening"), "EV");
        assert_eq!(monogram("  "), "?");
        // Deliberately accented: checks Unicode uppercasing of "É".
        assert_eq!(monogram("été chaud"), "ÉC");
    }
}
