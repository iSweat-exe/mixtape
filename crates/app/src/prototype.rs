//! Écran de test du milestone 2 : vérifie dans une vraie fenêtre ce que la
//! maquette demande à GPUI. Il disparaîtra quand la structure de l'app existera.

use std::f32::consts::TAU;
use std::path::PathBuf;
use std::time::Duration;

use mixtape_core::ProviderId;
use mixtape_theme::{BackgroundKind, BackgroundMotion, Theme, ThemeChoice};
use mixtape_ui::chrome::TitleBar;
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::{Pseudo, t};
use mixtape_ui::{ActiveTheme, InitReport, ToHsla, glow, icons};

pub struct Prototype {
    report: InitReport,
    user_themes_dir: Option<PathBuf>,
    _subscriptions: Vec<Subscription>,
}

impl Prototype {
    pub fn new(
        report: InitReport,
        user_themes_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            let appearance = mixtape_ui::theme::appearance_of(window.appearance());
            mixtape_ui::theme::set_appearance(appearance, cx);
        });
        let mut subscriptions = vec![appearance];
        subscriptions.extend(mixtape_ui::observe_design(cx));
        Self {
            report,
            user_themes_dir,
            _subscriptions: subscriptions,
        }
    }
}

impl Render for Prototype {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;

        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c.surface.hsla())
            .text_color(c.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .text_size(px(theme.typography.size_md))
            .when(theme.background.kind == BackgroundKind::Gradient, |d| {
                d.child(ambient(&theme))
            })
            .child(TitleBar::new().child(search_pill(&theme)))
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(32.0))
                    .pt(px(theme.space.md))
                    .pb(px(32.0))
                    .flex()
                    .flex_col()
                    .gap(px(28.0))
                    .child(header(&theme))
                    .child(theme_section(&theme, cx))
                    .child(language_section(&theme))
                    .child(colors_section(&theme))
                    .child(buttons_section(&theme))
                    .child(services_section(&theme))
                    .child(glass_card(&theme))
                    .child(status(
                        &self.report,
                        self.user_themes_dir.as_ref(),
                        &theme,
                        cx,
                    )),
            )
    }
}

/// Dégradé ambiant de la maquette : deux halos (sauge en haut à droite, ambre en
/// bas à gauche) qui dérivent lentement. Voir `mixtape_ui::glow`.
fn ambient(theme: &Theme) -> impl IntoElement {
    let sage = mixtape_theme::Color::rgb(0x8F, 0xB8, 0xA8);
    let animate = theme.background.motion == BackgroundMotion::Full;

    let halos = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            glow::radial_img(sage, 0.30)
                .absolute()
                .w(px(1400.0))
                .h(px(820.0))
                .top(px(-420.0))
                .right(px(-360.0)),
        )
        .child(
            glow::radial_img(theme.colors.accent, 0.16)
                .absolute()
                .w(px(1100.0))
                .h(px(760.0))
                .bottom(px(-420.0))
                .left(px(-120.0)),
        );

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .overflow_hidden()
        .child(if animate {
            halos
                .with_animation(
                    "ambient-drift",
                    Animation::new(Duration::from_secs(18)).repeat(),
                    |el, t| {
                        // Aller-retour doux : 0 → 1 → 0 sur un cycle.
                        let s = (1.0 - (t * TAU).cos()) / 2.0;
                        el.left(px(-40.0 * s)).top(px(30.0 * s))
                    },
                )
                .into_any_element()
        } else {
            halos.into_any_element()
        })
}

fn search_pill(theme: &Theme) -> impl IntoElement {
    let c = &theme.colors;
    div()
        .id("search")
        .occlude()
        .flex()
        .items_center()
        .gap(px(10.0))
        .h(px(28.0))
        .w(px(420.0))
        .min_w_0()
        .px(px(12.0))
        .rounded(px(theme.shape.radius_sm + 2.0))
        .bg(c.surface_raised.hsla())
        .border_1()
        .border_color(c.text_primary.alpha(0.07))
        .text_color(c.text_secondary.hsla())
        .text_size(px(theme.typography.size_sm))
        .cursor_text()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(t!("search-placeholder")),
        )
        .child(
            div()
                .font_family(theme.typography.font_mono.clone())
                .text_size(px(11.0))
                .px(px(6.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(c.text_primary.alpha(0.07))
                .child("Ctrl K"),
        )
}

fn header(theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(theme.typography.size_xl))
                .font_weight(FontWeight::BOLD)
                .child(t!("greeting-evening", name = "Sacha")),
        )
        .child(
            div()
                .text_color(theme.colors.text_secondary.hsla())
                .child(format!("{} · {}", t!("proto-title"), t!("proto-subtitle"))),
        )
}

fn section(theme: &Theme, title: String) -> Div {
    div().flex().flex_col().gap(px(theme.space.md)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text_secondary.hsla())
            .child(title.to_uppercase()),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Variant {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

/// Bouton de 40 px, comme dans la maquette. Version minimale : le vrai composant
/// viendra au milestone suivant.
fn button(
    id: impl Into<ElementId>,
    label: String,
    variant: Variant,
    theme: &Theme,
) -> Stateful<Div> {
    let c = &theme.colors;
    let (bg, fg, border) = match variant {
        Variant::Primary => (c.accent.hsla(), c.on_accent.hsla(), None),
        Variant::Secondary => (
            c.surface_raised.hsla(),
            c.text_primary.hsla(),
            Some(c.border.hsla()),
        ),
        Variant::Quiet => (transparent_black(), c.text_primary.hsla(), None),
        Variant::Danger => (c.danger.alpha(0.14), c.danger.hsla(), None),
    };
    let hover = match variant {
        Variant::Quiet => c.text_primary.alpha(0.06),
        _ => bg.blend(white().opacity(0.08)),
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(40.0))
        .px(px(16.0))
        .rounded(px(8.0))
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .when_some(border, |d, b| d.border_1().border_color(b))
        .hover(move |s| s.bg(hover))
        .active(|s| s.opacity(0.85))
        .child(label)
}

fn theme_section(theme: &Theme, cx: &App) -> impl IntoElement {
    let manager = mixtape_ui::theme::manager(cx);
    let choice = manager.choice().clone();
    let themes: Vec<(String, String)> = manager
        .registry()
        .list()
        .map(|t| (t.id.to_owned(), t.name.to_owned()))
        .collect();

    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme.space.sm))
        .child(
            button(
                "theme-system",
                t!("theme-follow-system"),
                if choice == ThemeChoice::default() {
                    Variant::Primary
                } else {
                    Variant::Secondary
                },
                theme,
            )
            .on_click(|_, _, cx| mixtape_ui::theme::set_choice(ThemeChoice::default(), cx)),
        );
    for (id, name) in themes {
        let selected = choice == ThemeChoice::Fixed(id.clone());
        row = row.child(
            button(
                SharedString::from(format!("theme-{id}")),
                name,
                if selected {
                    Variant::Primary
                } else {
                    Variant::Secondary
                },
                theme,
            )
            .on_click(move |_, _, cx| {
                mixtape_ui::theme::set_choice(ThemeChoice::Fixed(id.clone()), cx);
            }),
        );
    }
    section(theme, t!("section-theme")).child(row)
}

fn language_section(theme: &Theme) -> impl IntoElement {
    let current = mixtape_i18n::current();
    let mut row = div().flex().flex_row().flex_wrap().gap(px(theme.space.sm));
    for lang in mixtape_i18n::available_languages() {
        let selected = current.languages().first() == Some(&lang);
        let label = mixtape_i18n::language_name(&lang);
        row = row.child(
            button(
                SharedString::from(format!("lang-{lang}")),
                label,
                if selected {
                    Variant::Primary
                } else {
                    Variant::Secondary
                },
                theme,
            )
            .on_click(move |_, _, cx| {
                mixtape_ui::i18n::set_languages(std::slice::from_ref(&lang), cx);
            }),
        );
    }
    let pseudo_on = current.pseudo() != Pseudo::Off;
    row = row.child(
        button(
            "pseudo",
            t!("pseudo-locale"),
            if pseudo_on {
                Variant::Primary
            } else {
                Variant::Quiet
            },
            theme,
        )
        .on_click(move |_, _, cx| {
            let next = if pseudo_on {
                Pseudo::Off
            } else {
                Pseudo::Elongated
            };
            mixtape_ui::i18n::set_pseudo(next, cx);
        }),
    );
    section(theme, t!("section-language")).child(row)
}

fn colors_section(theme: &Theme) -> impl IntoElement {
    let c = &theme.colors;
    let swatches = [
        ("surface", c.surface),
        ("surface_raised", c.surface_raised),
        ("text_primary", c.text_primary),
        ("text_secondary", c.text_secondary),
        ("accent", c.accent),
        ("on_accent", c.on_accent),
        ("border", c.border),
        ("focus_ring", c.focus_ring),
        ("success", c.success),
        ("warning", c.warning),
        ("danger", c.danger),
        ("now_playing", c.now_playing),
    ];
    let grid = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme.space.md))
        .children(swatches.into_iter().map(|(name, color)| {
            div()
                .w(px(132.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .h(px(48.0))
                        .rounded(px(theme.shape.radius_sm))
                        .bg(color.hsla())
                        .border_1()
                        .border_color(theme.colors.text_primary.alpha(0.08)),
                )
                .child(div().text_size(px(theme.typography.size_sm)).child(name))
                .child(
                    div()
                        .font_family(theme.typography.font_mono.clone())
                        .text_size(px(11.0))
                        .text_color(theme.colors.text_secondary.hsla())
                        .child(color.to_string()),
                )
        }));
    section(theme, t!("section-colors")).child(grid)
}

fn buttons_section(theme: &Theme) -> impl IntoElement {
    section(theme, t!("section-buttons")).child(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(theme.space.sm))
            .child(button(
                "b-primary",
                t!("button-primary"),
                Variant::Primary,
                theme,
            ))
            .child(button(
                "b-secondary",
                t!("button-secondary"),
                Variant::Secondary,
                theme,
            ))
            .child(button("b-quiet", t!("button-quiet"), Variant::Quiet, theme))
            .child(button(
                "b-danger",
                t!("button-danger"),
                Variant::Danger,
                theme,
            )),
    )
}

fn services_section(theme: &Theme) -> impl IntoElement {
    let pill = |provider: ProviderId, label: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(14.0))
            .bg(theme.colors.surface_raised.hsla())
            .text_size(px(theme.typography.size_sm))
            .text_color(theme.colors.text_secondary.hsla())
            .child(icons::service_icon(provider))
            .child(label)
    };
    section(theme, t!("section-services")).child(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(theme.space.sm))
            .child(pill(ProviderId::Spotify, "Spotify"))
            .child(pill(ProviderId::YtMusic, "YouTube Music"))
            .child(pill(ProviderId::SoundCloud, "SoundCloud"))
            .child(
                div()
                    .ml(px(theme.space.lg))
                    .font_family(theme.typography.font_mono.clone())
                    .text_color(theme.colors.text_secondary.hsla())
                    .child("3:44 · 1 234,5"),
            ),
    )
}

fn glass_card(theme: &Theme) -> impl IntoElement {
    let c = &theme.colors;
    div()
        .max_w(px(560.0))
        .p(px(18.0))
        .rounded(px(theme.shape.radius_md))
        .bg(c.surface_raised.alpha(theme.background.glass))
        .border_1()
        .border_color(c.text_primary.alpha(0.06))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(t!("glass-title")),
        )
        .child(
            div()
                .text_size(px(theme.typography.size_sm))
                .text_color(c.text_secondary.hsla())
                .child(t!("glass-body")),
        )
}

fn status(
    report: &InitReport,
    user_dir: Option<&PathBuf>,
    theme: &Theme,
    cx: &App,
) -> impl IntoElement {
    let c = &theme.colors;
    let manager = mixtape_ui::theme::manager(cx);
    let line = |text: String, color: Hsla| {
        div()
            .text_size(px(theme.typography.size_sm))
            .text_color(color)
            .child(text)
    };
    let mut lines = div().flex().flex_col().gap(px(4.0));
    lines = lines.child(line(
        t!("fonts-status", count = report.fonts_loaded),
        if report.fonts_loaded > 0 {
            c.success.hsla()
        } else {
            c.warning.hsla()
        },
    ));
    if let Some(dir) = user_dir {
        lines = lines.child(line(
            t!("theme-hot-reload", dir = dir.display().to_string()),
            c.text_secondary.hsla(),
        ));
    }
    if let Some(e) = &report.watch_error {
        lines = lines.child(line(e.clone(), c.warning.hsla()));
    }
    if let Some(e) = manager.error() {
        lines = lines.child(line(
            t!("theme-error", error = e.to_string()),
            c.danger.hsla(),
        ));
    }
    for e in manager.file_errors() {
        lines = lines.child(line(
            format!("{} — {}", e.path.display(), e.error),
            c.danger.hsla(),
        ));
    }
    for w in manager.warnings() {
        lines = lines.child(line(w.to_string(), c.warning.hsla()));
    }
    lines
}
