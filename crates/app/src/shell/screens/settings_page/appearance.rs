//! Appearance tab: theme cards, background and live preview.

use super::*;

impl AppShell {
    pub(super) fn theme_cards(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let manager = mixtape_ui::theme::manager(cx);
        let current = manager.current().id.clone();
        let registry = manager.registry();
        let themes: Vec<(String, String, bool, Option<mixtape_theme::Theme>)> = registry
            .list()
            .map(|t| {
                (
                    t.id.to_owned(),
                    t.name.to_owned(),
                    matches!(t.origin, Origin::User(_)),
                    registry.resolve(t.id).ok(),
                )
            })
            .collect();
        let theme = cx.theme();
        let c = &theme.colors;
        let width = self.settings_left_width();
        let cols = ((width + 12.0) / (130.0 + 12.0)).floor().clamp(1.0, 4.0) as usize;
        let cell = (width - 12.0 * (cols as f32 - 1.0)) / cols as f32;
        div().flex().flex_wrap().gap(px(12.0)).children(themes.into_iter().map(
            |(id, name, user, resolved)| {
                let on = id == current;
                let hover = c.text_primary.alpha(0.18);
                let (kind, preview) = match &resolved {
                    Some(t) => (
                        match t.kind {
                            ThemeKind::Dark => t!("theme-kind-dark"),
                            ThemeKind::Light => t!("theme-kind-light"),
                        },
                        theme_preview(t),
                    ),
                    None => (String::new(), div().h(px(64.0))),
                };
                let sub = if id == "bobine-dark" {
                    t!("theme-sub-default", kind = kind)
                } else if user {
                    t!("theme-sub-user", kind = kind)
                } else {
                    kind
                };
                let choice = ThemeChoice::Fixed(id.clone());
                div()
                    .id(SharedString::from(format!("theme-card-{id}")))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .w(px(cell))
                    .p(px(10.0))
                    .rounded(px(12.0))
                    .bg(c.surface_raised.alpha(0.8))
                    .cursor_pointer()
                    .when(on, |d| d.border_2().border_color(c.accent.hsla()))
                    .when(!on, |d| {
                        d.border_1()
                            .border_color(c.text_primary.alpha(0.08))
                            .hover(move |s| s.border_color(hover))
                    })
                    .on_click(move |_, _, cx| mixtape_ui::theme::set_choice(choice.clone(), cx))
                    .child(preview)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .px(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(relative(1.3))
                                    .text_color(c.text_secondary.hsla())
                                    .child(sub),
                            ),
                    )
            },
        ))
    }

    pub(super) fn appearance_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cards = self.theme_cards(cx);
        let errors: Vec<(String, String)> = mixtape_ui::theme::manager(cx)
            .file_errors()
            .iter()
            .map(|e| {
                let file = e
                    .path
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default();
                (file, e.error.to_string())
            })
            .collect();
        let background = self.background_section(cx).into_any_element();
        let switches = self.appearance_switches(cx).into_any_element();
        let language = self.language_section(cx).into_any_element();
        let preview = self.live_preview(cx).into_any_element();
        let theme = cx.theme();
        let c = &theme.colors;
        let left = div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .w(px(self.settings_left_width()))
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .child(heading(t!("settings-theme")))
                            .child(
                                div()
                                    .font_family(theme.typography.font_mono.clone())
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child("~/.config/mixtape/themes/*.toml"),
                            ),
                    )
                    .child(cards)
                    .children(errors.into_iter().map(|(file, error)| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(10.0))
                            .px(px(16.0))
                            .py(px(13.0))
                            .rounded(px(10.0))
                            .bg(c.danger.alpha(0.08))
                            .border_1()
                            .border_color(c.danger.alpha(0.35))
                            .child(
                                div()
                                    .pt(px(1.0))
                                    .text_color(c.danger.hsla())
                                    .child(Icon::new(IconName::AlertCircle).size(px(16.0))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.0))
                                    .line_height(relative(1.5))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .font_family(theme.typography.font_mono.clone())
                                                    .child(format!("{file},")),
                                            )
                                            .child(t!("theme-file-error", error = error)),
                                    ),
                            )
                    })),
            )
            .child(background)
            .child(switches)
            .child(language);

        let wide = self.main_width >= 1000.0;
        div()
            .flex()
            .when(wide, |d| d.flex_row().items_start().gap(px(33.0)))
            .when(!wide, |d| d.flex_col().gap(px(32.0)))
            .child(left)
            .child(div().when(wide, |d| d.flex_1().min_w_0()).child(preview))
    }

    pub(super) fn background_section(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current = self.background_choice(cx);
        let width = self.settings_left_width();
        let a = &self.settings.appearance;
        let (dim, blur) = (a.dim, a.blur);
        let file_name = |p: &Option<std::path::PathBuf>| {
            p.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
        };
        let (image_name, video_name) = (file_name(&a.image_path), file_name(&a.video_path));
        let (has_image, has_video) = (a.image_path.is_some(), a.video_path.is_some());
        let error = self.visuals.error.clone();
        let theme = cx.theme();
        let c = &theme.colors;
        let options = [
            (BackgroundChoice::Artwork, IconName::Image, t!("bg-artwork"), t!("bg-artwork-sub")),
            (
                BackgroundChoice::Image,
                IconName::Image,
                t!("bg-image"),
                image_name.clone().unwrap_or_else(|| t!("bg-image-sub")),
            ),
            (
                BackgroundChoice::Video,
                IconName::Video,
                t!("bg-video"),
                video_name.clone().unwrap_or_else(|| t!("bg-video-sub")),
            ),
            (
                BackgroundChoice::Visualizer,
                IconName::Volume,
                t!("bg-visualizer"),
                t!("bg-visualizer-sub"),
            ),
            (
                BackgroundChoice::Gradient,
                IconName::Gradient,
                t!("bg-gradient"),
                t!("bg-gradient-sub"),
            ),
            (BackgroundChoice::Plain, IconName::Square, t!("bg-plain"), t!("bg-plain-sub")),
        ];
        let cell = (width - 5.0 * 10.0) / 6.0;
        let slider = |id: &'static str,
                      title: String,
                      value: String,
                      ratio: f32,
                      on_change: SliderHandler| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(8.0))
                .child(
                    div().flex().justify_between().text_size(px(14.0)).child(title).child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(value),
                    ),
                )
                .child(Slider::new(id, ratio).thumb_always(true).on_change(on_change))
        };
        let this = cx.entity().downgrade();
        let this2 = this.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(heading(t!("settings-background")))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .line_height(relative(1.45))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("settings-background-body")),
                    ),
            )
            .child(div().flex().gap(px(10.0)).children(options.into_iter().map(
                |(value, icon, title, sub)| {
                    let on = value == current;
                    let hover = c.text_primary.alpha(0.18);
                    div()
                        .id(SharedString::from(format!("bg-{value:?}")))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .w(px(cell))
                        .h(px(100.0))
                        .p(px(11.0))
                        .rounded(px(10.0))
                        .cursor_pointer()
                        .when(on, |d| {
                            d.border_2().border_color(c.accent.hsla()).bg(c.accent.alpha(0.08))
                        })
                        .when(!on, |d| {
                            d.border_1()
                                .border_color(c.text_primary.alpha(0.1))
                                .bg(c.surface_raised.alpha(0.7))
                                .hover(move |s| s.border_color(hover))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // Image or video without a file, or card already selected: ask for the file.
                            let needs_file = match value {
                                BackgroundChoice::Image => !has_image || on,
                                BackgroundChoice::Video => !has_video || on,
                                _ => false,
                            };
                            if needs_file {
                                this.pick_background_file(value, cx);
                            } else {
                                this.update_appearance(cx, |a| a.background = Some(value))
                            }
                        }))
                        .child(Icon::new(icon).size(px(16.0)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .line_height(relative(1.3))
                                        .text_color(c.text_secondary.hsla())
                                        .child(sub),
                                ),
                        )
                },
            )))
            .when_some(error, |d, e| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .text_color(c.danger.hsla())
                        .child(Icon::new(IconName::AlertCircle).size(px(14.0)))
                        .child(e),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(28.0))
                    .pt(px(8.0))
                    .child(slider(
                        "bg-dim",
                        t!("bg-dim"),
                        t!("percent", value = (dim * 100.0).round() as i64),
                        dim,
                        Box::new(move |v, _, cx| {
                            let _ =
                                this.update(cx, |s, cx| s.update_appearance(cx, |a| a.dim = *v));
                        }),
                    ))
                    .child(slider(
                        "bg-blur",
                        t!("bg-blur"),
                        t!("pixels", value = blur.round() as i64),
                        blur / 48.0,
                        Box::new(move |v, _, cx| {
                            let _ = this2.update(cx, |s, cx| {
                                s.update_appearance(cx, |a| a.blur = (*v * 48.0).round())
                            });
                        }),
                    )),
            )
    }

    /// Live preview: a small home screen with the chosen background and theme.
    pub(super) fn live_preview(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let choice = self.background_choice(cx);
        let a = self.settings.appearance.clone();
        let now = self.now_playing();
        let theme = cx.theme();
        let c = &theme.colors;
        let s = &theme.syntax;
        let mono = theme.typography.font_mono.clone();
        let (title, artist, color) = match &now {
            Some(n) => (n.title.clone(), n.artist.clone(), n.color),
            None => {
                let d = &self.demo_tracks[0];
                (d.title.to_owned(), d.artist.to_owned(), d.color)
            }
        };
        let glow_color = match choice {
            BackgroundChoice::Artwork => Some(color),
            BackgroundChoice::Plain => None,
            _ => Some(mixtape_theme::Color::rgb(0x8F, 0xB8, 0xA8)),
        };
        let skeleton = |w: f32, h: f32, alpha: f32| {
            div().w(px(w)).h(px(h)).rounded(px(h / 2.0)).bg(c.text_primary.alpha(alpha))
        };
        let tiles = self.lib.playlists.iter().take(3).map(|p| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.0))
                .p(px(6.0))
                .rounded(px(8.0))
                .bg(c.surface_raised.alpha(theme.background.glass.min(0.85)))
                .child(div().h(px(82.0)).rounded(px(5.0)).bg(p.color.hsla()))
                .child(div().truncate().text_size(px(10.0)).child(p.title.clone()))
        });
        let kind = match choice {
            BackgroundChoice::Artwork => "artwork",
            BackgroundChoice::Image => "image",
            BackgroundChoice::Video => "video",
            BackgroundChoice::Visualizer => "visualizer",
            BackgroundChoice::Gradient => "gradient",
            BackgroundChoice::Plain => "none",
        };
        let key = |k: &str| div().text_color(s.key.hsla()).child(format!("{k:<6}"));
        let punct = |p: &str| div().text_color(s.punct.hsla()).child(p.to_owned());
        let comment =
            |text: String| div().pl(px(16.0)).text_color(s.punct.hsla()).child(format!("# {text}"));
        let line = || div().flex().gap(px(6.0));
        let toml = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(16.0))
            .rounded(px(12.0))
            .bg(c.surface.mix(mixtape_theme::Color::BLACK, 0.25).hsla())
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .font_family(mono)
            .text_size(px(12.5))
            .child(
                div()
                    .flex()
                    .child(punct("["))
                    .child(div().text_color(s.section.hsla()).child("background"))
                    .child(punct("]")),
            )
            .child(
                line()
                    .child(key("kind"))
                    .child(punct("="))
                    .child(div().text_color(s.string.hsla()).child(format!("\"{kind}\"")))
                    .child(comment("none | gradient | image | video | artwork".into())),
            )
            .child(
                line()
                    .child(key("dim"))
                    .child(punct("="))
                    .child(div().text_color(s.number.hsla()).child(format!("{:.2}", a.dim)))
                    .child(comment(t!("toml-dim"))),
            )
            .child(
                line()
                    .child(key("blur"))
                    .child(punct("="))
                    .child(
                        div()
                            .text_color(s.number.hsla())
                            .child(format!("{}", a.blur.round() as i64)),
                    )
                    .child(comment(t!("toml-blur"))),
            )
            .child(line().child(key("motion")).child(punct("=")).child(
                div().text_color(s.string.hsla()).child(if a.reduce_motion {
                    "\"reduced\""
                } else {
                    "\"full\""
                }),
            ));
        let description = match choice {
            BackgroundChoice::Artwork => t!("preview-artwork"),
            BackgroundChoice::Image => t!("preview-image"),
            BackgroundChoice::Video => t!("preview-video"),
            BackgroundChoice::Visualizer => t!("preview-visualizer"),
            BackgroundChoice::Gradient => t!("preview-gradient"),
            BackgroundChoice::Plain => t!("preview-plain"),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text_secondary.hsla())
                    .child(t!("settings-live-preview").to_uppercase()),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .h(px(360.0))
                    .rounded(px(16.0))
                    .overflow_hidden()
                    .bg(c.surface.hsla())
                    .border_1()
                    .border_color(c.text_primary.alpha(0.08))
                    .children(
                        glow_color.map(|g| {
                            glow::halo(g, 0.45, 640.0, 520.0).top(px(-120.0)).left(px(60.0))
                        }),
                    )
                    .child(div().absolute().top_0().left_0().size_full().bg(hsla(
                        0.0,
                        0.0,
                        0.0,
                        a.dim * 0.5,
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .w(px(133.0))
                                    .p(px(12.0))
                                    .bg(c.surface.alpha(0.82))
                                    .child(
                                        div().w(px(68.0)).h(px(6.0)).rounded(px(3.0)).bg(
                                            glow_color.map_or(c.text_primary.alpha(0.3), |g| {
                                                g.alpha(0.8)
                                            }),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .h(px(20.0))
                                            .rounded(px(5.0))
                                            .bg(c.text_primary.alpha(0.1)),
                                    )
                                    .child(skeleton(90.0, 4.0, 0.25))
                                    .child(skeleton(80.0, 4.0, 0.2))
                                    .child(skeleton(86.0, 4.0, 0.2)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .gap(px(12.0))
                                    .p(px(16.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::BOLD)
                                            .child(self.greeting()),
                                    )
                                    .child(div().flex().gap(px(8.0)).children(tiles)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .h(px(61.0))
                            .px(px(14.0))
                            .bg(c.surface.mix(mixtape_theme::Color::BLACK, 0.3).alpha(0.85))
                            .border_t_1()
                            .border_color(c.text_primary.alpha(0.06))
                            .child(div().size(px(36.0)).rounded(px(5.0)).bg(color.hsla()))
                            .child(Equalizer::new("preview-eq"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(c.text_secondary.hsla())
                                            .child(artist),
                                    ),
                            )
                            .child(div().size(px(32.0)).rounded_full().bg(
                                if a.accent_from_artwork { color.hsla() } else { c.accent.hsla() },
                            )),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(relative(1.5))
                    .text_color(c.text_secondary.hsla())
                    .child(description),
            )
            .child(toml)
    }
}
