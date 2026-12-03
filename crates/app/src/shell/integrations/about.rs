//! Settings › About: version, update, platform and where the app keeps its files.

use mixtape_core::layout;
use mixtape_ui::components::{Button, ButtonSize, ButtonVariant};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::shell::AppShell;
use crate::shell::overlays::polish::UpdateState;
use crate::shell::widgets::{card, heading, note};
use crate::update;

const REPOSITORY: &str = "https://github.com/iSweat-exe/mixtape";

/// Outcome of the last check for updates asked from this page.
#[derive(Debug, Clone, Default)]
pub enum AboutCheck {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Failed(String),
}

fn path_text(path: Option<std::path::PathBuf>) -> String {
    path.map_or_else(|| "-".to_owned(), |p| p.display().to_string())
}

impl AppShell {
    /// The facts shown on the page, one per line: also what "Copy" puts on the clipboard.
    fn about_facts(&self) -> Vec<(String, String)> {
        vec![
            (t!("about-version"), update::CURRENT.to_owned()),
            (t!("about-channel"), update::channel().label().to_owned()),
            (t!("about-platform"), update::platform()),
            (t!("about-config"), path_text(layout::config_dir())),
            (t!("about-data"), path_text(layout::data_dir())),
            (t!("about-cache"), path_text(layout::cache_dir())),
            (t!("about-logs"), path_text(layout::logs_dir())),
            (t!("about-license"), "GPL-3.0".to_owned()),
        ]
    }

    /// Asks the update feed, and says what it answered.
    fn check_update_now(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = update::feed_url() else {
            self.sys.about_check = AboutCheck::Failed(t!("about-no-feed"));
            cx.notify();
            return;
        };
        self.sys.about_check = AboutCheck::Checking;
        cx.notify();
        let task = cx.background_executor().spawn(async move { update::check(url) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.sys.about_check = match result {
                    Ok(Some(release)) => {
                        if matches!(shell.polish.update, UpdateState::Idle | UpdateState::Failed(_))
                        {
                            shell.polish.update = UpdateState::Available(release);
                        }
                        AboutCheck::Idle
                    }
                    Ok(None) => AboutCheck::UpToDate,
                    Err(e) => AboutCheck::Failed(e),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn about_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let facts = self.about_facts();
        let report = facts.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");

        let status = match (&self.polish.update, &self.sys.about_check) {
            (UpdateState::Available(r), _) => {
                t!("update-available", version = r.version.to_string())
            }
            (UpdateState::Downloading(r, ..), _) => {
                t!("update-downloading", version = r.version.to_string())
            }
            (UpdateState::Ready(r, _), _) => {
                t!("update-ready-title", version = r.version.to_string())
            }
            (UpdateState::Failed(_), _) => t!("update-failed"),
            (_, AboutCheck::Checking) => t!("about-checking"),
            (_, AboutCheck::UpToDate) => t!("about-up-to-date"),
            (_, AboutCheck::Failed(e)) => t!("about-check-failed", error = e.clone()),
            _ => t!("about-not-checked"),
        };
        let checking = matches!(self.sys.about_check, AboutCheck::Checking);
        let updates = card(cx)
            .child(heading(t!("about-updates")))
            .child(div().text_size(px(13.0)).child(status))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("about-check")
                            .label(t!("about-check"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .disabled(checking)
                            .on_click(cx.listener(|this, _, _, cx| this.check_update_now(cx))),
                    )
                    .children(matches!(self.polish.update, UpdateState::Available(_)).then(|| {
                        Button::new("about-download")
                            .label(t!("update-download"))
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(|this, _, _, cx| this.download_update(cx)))
                    })),
            );

        let rows = facts.into_iter().map(|(label, value)| {
            div()
                .flex()
                .justify_between()
                .gap(px(16.0))
                .text_size(px(13.0))
                .child(div().flex_none().text_color(c.text_secondary.hsla()).child(label))
                .child(div().min_w_0().overflow_hidden().text_ellipsis().child(value))
        });
        let info = card(cx).child(heading(t!("about-app"))).children(rows).child(
            div()
                .flex()
                .gap(px(8.0))
                .child(
                    Button::new("about-copy")
                        .label(t!("about-copy"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(report.clone()));
                        }),
                )
                .child(
                    Button::new("about-source")
                        .label(t!("about-source"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(|_, _, cx| cx.open_url(REPOSITORY)),
                ),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(860.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c.text_primary.hsla())
                            .child(t!("about-title")),
                    )
                    .child(div().max_w(px(620.0)).child(note(t!("about-intro"), cx))),
            )
            .child(updates)
            .child(info)
            .into_any_element()
    }
}
