//! Changement de langue à chaud : met à jour `mixtape-i18n` puis redessine.

use gpui::{App, Context, Global, Subscription};
pub use mixtape_i18n::{LanguageIdentifier, Pseudo, t};

/// Marqueur global : sa mise à jour signale aux vues que la langue a changé.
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

/// Redessine la vue à chaque changement de langue.
pub fn observe<V: 'static>(cx: &mut Context<V>) -> Subscription {
    cx.observe_global::<LocaleState>(|_, cx| cx.notify())
}
