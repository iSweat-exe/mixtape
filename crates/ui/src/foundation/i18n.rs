//! Hot language switching: updates `mixtape-i18n` then redraws.

use gpui::{App, Context, Global, Subscription};
pub use mixtape_i18n::{LanguageIdentifier, Pseudo, t};

/// Global marker: updating it tells views that the language changed.
#[derive(Debug, Default)]
struct LocaleState {
    generation: u64,
}

impl Global for LocaleState {}

pub(crate) fn init(cx: &mut App) {
    cx.set_global(LocaleState::default());
}

fn changed(cx: &mut App) {
    cx.global_mut::<LocaleState>().generation += 1;
    cx.refresh_windows();
}

pub fn set_languages(
    languages: &[LanguageIdentifier],
    cx: &mut App,
) {
    mixtape_i18n::set_languages(languages);
    changed(cx);
}

pub fn set_pseudo(
    pseudo: Pseudo,
    cx: &mut App,
) {
    mixtape_i18n::set_pseudo(pseudo);
    changed(cx);
}

/// Redraws the view on each language change.
pub fn observe<V: 'static>(cx: &mut Context<V>) -> Subscription {
    cx.observe_global::<LocaleState>(|_, cx| cx.notify())
}
