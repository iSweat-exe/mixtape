//! Settings › About: version, release channel, update status and project links.

use mixtape_ui::components::{Button, ButtonSize, ButtonVariant};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::shell::AppShell;
use crate::shell::widgets::{card, heading, note};
use crate::update;

const REPOSITORY: &str = "https://github.com/iSweat-exe/mixtape";

/// One "label ... value" line of the information card.
fn info_row(
    label: String,
    value: String,
    cx: &App,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .text_size(px(13.0))
        .child(div().text_color(cx.theme().colors.text_secondary.hsla()).child(label))
        .child(div().font_weight(FontWeight::MEDIUM).child(value))
}

impl AppShell {
    /// What the update check last found, when there is no update to offer.
    fn about_update_status(&self) -> String {
        if self.polish.checking {
            return t!("about-checking");
        }
        if update::feed_url().is_none() {
            return t!("about-no-feed");
        }
        match &self.polish.last_check {
            Some(Ok(())) => t!("about-up-to-date"),
            Some(Err(e)) => t!("about-check-failed", error = e.clone()),
            None => String::new(),
        }
    }

    pub(in crate::shell) fn about_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let build = if cfg!(debug_assertions) { "debug" } else { "release" };
        let link = |id: &'static str, label: String, url: String, cx: &mut Context<Self>| {
            Button::new(id)
                .label(label)
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
        };
        let info = card(cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div().text_size(px(22.0)).font_weight(FontWeight::BOLD).child("Mixtape"),
                    )
                    .child(note(t!("about-tagline"), cx)),
            )
            .child(info_row(t!("about-version"), update::CURRENT.to_owned(), cx))
            .child(info_row(t!("about-channel"), update::channel().to_string(), cx))
            .child(info_row(t!("about-platform"), update::platform(), cx))
            .child(info_row(t!("about-build"), build.to_owned(), cx));

        let status = self.about_update_status();
        let checking = self.polish.checking;
        let busy = matches!(
            self.polish.update,
            crate::shell::polish::UpdateState::Downloading(..)
                | crate::shell::polish::UpdateState::Ready(..)
        );
        let updates = card(cx)
            .child(heading(t!("about-update-title")))
            .when(!status.is_empty(), |c| c.child(note(status, cx)))
            .child(
                div().flex().child(
                    Button::new("about-check")
                        .label(t!("about-check"))
                        .size(ButtonSize::Small)
                        .disabled(checking || busy || update::feed_url().is_none())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.check_update_now(cx);
                            cx.notify();
                        })),
                ),
            )
            .children(self.update_banner(cx));

        let links = card(cx).child(heading(t!("about-links"))).child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(link("about-github", t!("about-github"), REPOSITORY.to_owned(), cx))
                .child(link(
                    "about-releases",
                    t!("about-releases"),
                    format!("{REPOSITORY}/releases"),
                    cx,
                ))
                .child(link(
                    "about-issues",
                    t!("about-issues"),
                    format!("{REPOSITORY}/issues"),
                    cx,
                ))
                .child(link(
                    "about-license",
                    t!("about-license"),
                    format!("{REPOSITORY}/blob/main/LICENSE"),
                    cx,
                )),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .max_w(px(603.0))
            .child(info)
            .child(updates)
            .child(links)
            .into_any_element()
    }
}
