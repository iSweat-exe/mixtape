//! Carte « Bientôt disponibles » de la page Comptes : les services prévus et
//! leurs modes de connexion (voir `crate::providers`).

use mixtape_ui::components::{Badge, Tone};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla, icons};

use crate::shell::AppShell;
use crate::shell::player_bar::provider_name;

impl AppShell {
    pub(in crate::shell) fn planned_providers_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let providers = crate::providers::planned();
        if providers.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let c = &theme.colors;
        let rows = providers.iter().map(|p| {
            let modes = p.auth_modes().iter().map(|m| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(
                        Badge::new(if m.official {
                            t!("planned-official")
                        } else {
                            t!("planned-unofficial")
                        })
                        .tone(if m.official {
                            Tone::Success
                        } else {
                            Tone::Warning
                        }),
                    )
                    .child(t!(m.label_key))
            });
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(icons::service_icon(p.id()))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(provider_name(p.id())),
                        )
                        .child(div().flex_1())
                        .child(Badge::new(t!("planned-soon"))),
                )
                .children(modes)
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .p(px(20.0))
                .rounded(px(theme.shape.radius_md))
                .bg(c.surface_raised.alpha(theme.background.glass))
                .border_1()
                .border_color(c.text_primary.alpha(0.06))
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("planned-title")),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("planned-body")),
                )
                .children(rows),
        )
    }
}
