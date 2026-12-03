//! Library › History: what was listened to, with statistics over a period.

use std::time::{SystemTime, UNIX_EPOCH};

use mixtape_ui::components::{Button, ButtonSize, ButtonVariant, EmptyState, Segmented};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};
use mixtape_userdata::history::Period;

use crate::shell::AppShell;
use crate::shell::widgets::{card, heading, note};

/// How many artists and tracks the rankings show.
const TOP: usize = 5;
/// How many recent listens the page lists.
const RECENT: usize = 30;

/// "2 h 05" or "12 min", for a total listening time.
pub(in crate::shell) fn listening_time(ms: u64) -> String {
    let minutes = ms / 60_000;
    if minutes >= 60 {
        t!("history-hours-minutes", h = minutes / 60, m = format!("{:02}", minutes % 60))
    } else {
        t!("history-minutes", m = minutes)
    }
}

/// "just now", "5 min ago", "3 h ago", "2 d ago".
pub(in crate::shell) fn ago(
    now: u64,
    at: u64,
) -> String {
    let secs = now.saturating_sub(at);
    match secs {
        0..=59 => t!("history-ago-now"),
        60..=3599 => t!("history-ago-minutes", m = secs / 60),
        3600..=86_399 => t!("history-ago-hours", h = secs / 3600),
        _ => t!("history-ago-days", d = secs / 86_400),
    }
}

impl AppShell {
    pub(in crate::shell) fn history_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.listens.listen_history.is_empty() {
            let body = if self.settings.system.history {
                t!("history-empty-body")
            } else {
                t!("history-off")
            };
            return div()
                .flex()
                .justify_center()
                .pt(px(32.0))
                .child(EmptyState::new(IconName::Headphones, t!("history-empty-title")).body(body))
                .into_any_element();
        }
        let c = cx.theme().colors.clone();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let stats = self.listens.listen_history.stats(self.listens.history_period, now, TOP);
        let period = |value: Period| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.listens.history_period = value;
                cx.notify();
            })
        };
        let selected = match self.listens.history_period {
            Period::Week => 0,
            Period::Month => 1,
            Period::All => 2,
        };
        let tile = |value: String, label: String| {
            card(cx)
                .flex_1()
                .min_w(px(160.0))
                .child(div().text_size(px(24.0)).font_weight(FontWeight::BOLD).child(value))
                .child(note(label, cx))
        };
        let max_listens = stats.top_artists.first().map_or(1, |a| a.1.max(1));
        let artists = card(cx)
            .flex_1()
            .min_w(px(280.0))
            .child(heading(t!("history-top-artists")))
            .children(stats.top_artists.iter().map(|(name, listens, _)| {
                let ratio = *listens as f32 / max_listens as f32;
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .child(div().overflow_hidden().text_ellipsis().child(name.clone()))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!("history-listens", count = *listens)),
                            ),
                    )
                    .child(
                        div()
                            .h(px(4.0))
                            .w_full()
                            .rounded_full()
                            .bg(c.text_primary.alpha(0.1))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(c.accent.hsla()),
                            ),
                    )
            }));
        let tracks = card(cx)
            .flex_1()
            .min_w(px(280.0))
            .child(heading(t!("history-top-tracks")))
            .children(stats.top_tracks.iter().map(|(title, artist, listens)| {
                div()
                    .flex()
                    .justify_between()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().overflow_hidden().text_ellipsis().child(title.clone()))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(artist.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(c.text_secondary.hsla())
                            .child(t!("history-listens", count = *listens)),
                    )
            }));
        let recent = card(cx).child(heading(t!("history-recent"))).children(
            self.listens.listen_history.recent().take(RECENT).map(|l| {
                div()
                    .flex()
                    .justify_between()
                    .gap(px(12.0))
                    .text_size(px(13.0))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(format!("{} · {}", l.title, l.artist)),
                    )
                    .child(
                        div().flex_none().text_color(c.text_secondary.hsla()).child(ago(now, l.at)),
                    )
            }),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(heading(t!("history-stats-title")))
                    .child(
                        Segmented::new("history-period", selected)
                            .segment(t!("history-period-week"), period(Period::Week))
                            .segment(t!("history-period-month"), period(Period::Month))
                            .segment(t!("history-period-all"), period(Period::All)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.0))
                    .child(tile(listening_time(stats.total_ms), t!("history-stat-time")))
                    .child(tile(stats.listens.to_string(), t!("history-stat-listens")))
                    .child(tile(stats.distinct_tracks.to_string(), t!("history-stat-distinct"))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(12.0))
                    .child(artists)
                    .child(tracks),
            )
            .child(recent)
            .child(
                div().child(
                    Button::new("history-clear")
                        .label(t!("history-clear"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Err(e) = this.listens.listen_history.clear() {
                                tracing::warn!("history not cleared: {e}");
                            }
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{ago, listening_time};

    #[test]
    fn listening_time_switches_to_hours() {
        assert_eq!(listening_time(12 * 60_000), "12 min");
        assert_eq!(listening_time(125 * 60_000), "2 h 05 min");
    }

    #[test]
    fn relative_times_pick_the_right_unit() {
        assert_eq!(ago(1000, 990), "just now");
        assert_eq!(ago(10_000, 10_000 - 300), "5 min ago");
        assert_eq!(ago(100_000, 100_000 - 7_300), "2 h ago");
        assert_eq!(ago(1_000_000, 1_000_000 - 3 * 86_400), "3 d ago");
    }
}
