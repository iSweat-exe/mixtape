//! Source, kind and sort chips of the Search screen.

use mixtape_core::ProviderId;
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla, icons};

use crate::shell::AppShell;

use super::{SearchKind, SearchSort};

impl AppShell {
    pub(in crate::shell) fn set_search_filter(
        &mut self,
        filter: Option<ProviderId>,
        cx: &mut Context<Self>,
    ) {
        self.search.filter = filter;
        cx.notify();
    }

    pub(super) fn set_search_kind(
        &mut self,
        kind: SearchKind,
        cx: &mut Context<Self>,
    ) {
        self.search.kind = kind;
        // The order chosen may not exist for this kind of result (no year for songs).
        if !kind.sorts().contains(&self.search.sort) {
            self.search.sort = SearchSort::Relevance;
        }
        cx.notify();
    }

    pub(super) fn set_search_sort(
        &mut self,
        sort: SearchSort,
        cx: &mut Context<Self>,
    ) {
        self.search.sort = sort;
        cx.notify();
    }

    /// Chip with a text only (kind of result, order): same look as the service chips.
    #[allow(clippy::too_many_arguments, reason = "internal render function")]
    pub(super) fn option_chip(
        &self,
        id: SharedString,
        label: String,
        active: bool,
        small: bool,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let c = &theme.colors;
        let idle_fg = c.text_primary.mix(c.text_secondary, 0.35).hsla();
        div()
            .id(id)
            .flex()
            .items_center()
            .h(px(if small { 28.0 } else { 34.0 }))
            .px(px(if small { 12.0 } else { 14.0 }))
            .rounded(px(if small { 14.0 } else { 17.0 }))
            .border_1()
            .cursor_pointer()
            .text_size(px(if small { 12.0 } else { 13.0 }))
            .font_weight(FontWeight::MEDIUM)
            .when(active, |d| {
                d.bg(c.text_primary.hsla())
                    .border_color(c.text_primary.hsla())
                    .text_color(c.surface.hsla())
            })
            .when(!active, |d| {
                d.bg(c.surface_raised.hsla())
                    .border_color(c.text_primary.alpha(0.07))
                    .text_color(idle_fg)
            })
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
            .child(label)
    }

    /// What to show: all, songs, albums, EPs and singles, artists.
    pub(super) fn search_kind_chips(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        div().flex().flex_wrap().items_center().gap(px(8.0)).children(
            SearchKind::ALL.into_iter().map(|kind| {
                let label = match kind {
                    SearchKind::All => t!("search-all"),
                    SearchKind::Songs => t!("search-kind-songs"),
                    SearchKind::Albums => t!("search-albums"),
                    SearchKind::Singles => t!("search-singles"),
                    SearchKind::Artists => t!("search-artists"),
                };
                self.option_chip(
                    SharedString::from(format!("kind-{kind:?}")),
                    label,
                    self.search.kind == kind,
                    false,
                    move |this, cx| this.set_search_kind(kind, cx),
                    cx,
                )
            }),
        )
    }

    /// How to order what is shown.
    pub(super) fn search_sort_chips(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let label = div()
            .text_size(px(12.0))
            .text_color(theme.colors.text_secondary.hsla())
            .child(t!("search-sort-by"));
        div().flex().flex_wrap().items_center().gap(px(6.0)).child(label).children(
            self.search.kind.sorts().iter().map(|sort| {
                let sort = *sort;
                let label = match sort {
                    SearchSort::Relevance => t!("search-sort-relevance"),
                    SearchSort::Title if self.search.kind == SearchKind::Artists => {
                        t!("search-sort-name")
                    }
                    SearchSort::Title => t!("search-sort-title"),
                    SearchSort::Artist => t!("search-sort-artist"),
                    SearchSort::Year => t!("search-sort-year"),
                    SearchSort::Duration => t!("search-sort-duration"),
                };
                self.option_chip(
                    SharedString::from(format!("sort-{sort:?}")),
                    label,
                    self.search.sort == sort,
                    true,
                    move |this, cx| this.set_search_sort(sort, cx),
                    cx,
                )
            }),
        )
    }

    /// Service chip: light background when active, monospaced count.
    pub(super) fn search_chip(
        &self,
        id: &'static str,
        label: String,
        provider: Option<ProviderId>,
        count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let active = self.search.filter == provider;
        let idle_fg = c.text_primary.mix(c.text_secondary, 0.35).hsla();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(34.0))
            .px(px(14.0))
            .rounded(px(17.0))
            .border_1()
            .cursor_pointer()
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .when(active, |d| {
                d.bg(c.text_primary.hsla())
                    .border_color(c.text_primary.hsla())
                    .text_color(c.surface.hsla())
            })
            .when(!active, |d| {
                d.bg(c.surface_raised.hsla())
                    .border_color(c.text_primary.alpha(0.07))
                    .text_color(idle_fg)
            })
            .on_click(cx.listener(move |this, _, _, cx| this.set_search_filter(provider, cx)))
            .children(provider.map(icons::service_icon))
            .child(label)
            .child(
                div()
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(11.0))
                    .opacity(0.7)
                    .child(count.to_string()),
            )
    }
}
