//! Petits outils d'affichage partagés par les écrans : cartes, titres, notes,
//! noms de personnes, rôles, et dates relatives.

use chrono::{DateTime, Local, NaiveDate, TimeZone};
use mixtape_sync::{PlaylistView, PublicKey, Role};
use mixtape_theme::Color;
use mixtape_ui::components::Peer;
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use mixtape_core::now_ms;

/// Monogramme et couleur stables d'une playlist partagée.
pub(super) fn playlist_cover(p: &PlaylistView) -> (String, Color) {
    crate::library::placeholder(&p.title, &p.id.to_string())
}

/// Bandeau d'une playlist : sa pochette agrandie sous un voile en dégradé, ou
/// à défaut un dégradé de sa couleur. À compléter (hauteur, contenu posé dessus).
pub(super) fn playlist_banner(
    image: Option<std::path::PathBuf>,
    color: Color,
    radius: Pixels,
) -> Div {
    let tint = color.mix(Color::BLACK, 0.5);
    div()
        .relative()
        .w_full()
        .overflow_hidden()
        .rounded(radius)
        .bg(linear_gradient(
            135.0,
            linear_color_stop(color.mix(Color::BLACK, 0.15).hsla(), 0.0),
            linear_color_stop(tint.hsla(), 1.0),
        ))
        .when_some(image, |d, path| {
            d.child(
                img(path)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(radius)
                    .object_fit(ObjectFit::Cover),
            )
        })
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(radius)
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(hsla(0.0, 0.0, 0.0, 0.18), 0.0),
                    linear_color_stop(hsla(0.0, 0.0, 0.0, 0.72), 1.0),
                )),
        )
}

pub(super) fn role_name(role: Role) -> String {
    match role {
        Role::Owner => t!("role-owner"),
        Role::Editor => t!("role-editor"),
        Role::Reader => t!("role-reader"),
    }
}

pub(super) fn short(key: &PublicKey) -> String {
    key.fmt_short().to_string()
}

pub(super) fn person(pseudo: Option<&str>, key: &PublicKey) -> String {
    pseudo.map(str::to_owned).unwrap_or_else(|| short(key))
}

pub(super) fn peer_for(name: &str, key: &PublicKey, online: Option<bool>) -> Peer {
    let (_, color) = crate::library::placeholder(name, &key.to_z32());
    let peer = Peer::new(name.to_owned(), color).image(crate::avatars::path_of(key));
    match online {
        Some(on) => peer.online(on),
        None => peer,
    }
}

pub(super) fn card(cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.colors;
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(20.0))
        .rounded(px(theme.shape.radius_md))
        .bg(c.surface_raised.alpha(theme.background.glass))
        .border_1()
        .border_color(c.text_primary.alpha(0.06))
}

pub(super) fn heading(text: String) -> Div {
    div()
        .text_size(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

pub(super) fn field_label(text: String, cx: &App) -> Div {
    div()
        .text_size(px(13.0))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

pub(super) fn note(text: String, cx: &App) -> Div {
    div()
        .text_size(px(12.0))
        .line_height(relative(1.45))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

pub(super) fn mono(text: String, cx: &App) -> Div {
    div()
        .font_family(cx.theme().typography.font_mono.clone())
        .text_size(px(12.0))
        .child(text)
}

/// Ligne « libellé — valeur » du diagnostic.
pub(super) fn kv(label: String, value: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .min_h(px(28.0))
        .child(field_label(label, cx).w(px(180.0)).flex_none())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_w_0()
                .child(value),
        )
}

// ── Dates ─────────────────────────────────────────────────────────────────

/// Jour d'un instant par rapport à `today`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Day {
    Today,
    Yesterday,
    Earlier,
}

fn local(ms: u64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(ms as i64).single()
}

fn day_of(d: &DateTime<Local>, today: NaiveDate) -> Day {
    let day = d.date_naive();
    if day == today {
        Day::Today
    } else if Some(day) == today.pred_opt() {
        Day::Yesterday
    } else {
        Day::Earlier
    }
}

/// « il y a 3 min », depuis `now`.
fn ago_since(ms: u64, now: u64) -> String {
    let s = now.saturating_sub(ms) / 1000;
    match s {
        0..=59 => t!("sync-ago-now"),
        60..=3599 => t!("sync-ago-min", n = s / 60),
        _ => t!("sync-ago-h", n = s / 3600),
    }
}

pub(super) fn ago(ms: u64) -> String {
    ago_since(ms, now_ms())
}

/// Heure aujourd'hui, « hier », sinon la date courte.
pub(super) fn short_when(ms: u64) -> String {
    let Some(d) = local(ms) else {
        return String::new();
    };
    match day_of(&d, Local::now().date_naive()) {
        Day::Today => d.format("%H:%M").to_string(),
        Day::Yesterday => t!("activity-yesterday").to_lowercase(),
        Day::Earlier => d.format("%d/%m").to_string(),
    }
}

/// « 18:02 ».
pub(super) fn clock(ms: u64) -> String {
    local(ms)
        .map(|d| d.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// Section du fil : Aujourd'hui, Hier, ou la date.
pub(super) fn day_label(ms: u64) -> String {
    let Some(d) = local(ms) else {
        return String::new();
    };
    match day_of(&d, Local::now().date_naive()) {
        Day::Today => t!("activity-today"),
        Day::Yesterday => t!("activity-yesterday"),
        Day::Earlier => d.format("%d/%m/%Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Day, day_of, local};
    use chrono::{Duration, Local, TimeZone};

    #[test]
    fn days_are_relative_to_today() {
        let noon = Local
            .with_ymd_and_hms(2026, 3, 1, 12, 0, 0)
            .single()
            .unwrap();
        let today = noon.date_naive();
        let at = |d: chrono::DateTime<Local>| local(d.timestamp_millis() as u64).unwrap();
        assert_eq!(day_of(&at(noon), today), Day::Today);
        // Changement de mois : le 28 février est « hier » le 1er mars.
        assert_eq!(
            day_of(&at(noon - Duration::hours(24)), today),
            Day::Yesterday
        );
        assert_eq!(day_of(&at(noon - Duration::hours(48)), today), Day::Earlier);
        assert_eq!(day_of(&at(noon + Duration::hours(24)), today), Day::Earlier);
    }
}
