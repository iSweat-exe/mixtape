//! YouTube Music recommendations on the home page.

use mixtape_provider_ytmusic::{HomeItem, HomePage, HomeShelf};

use super::*;
use crate::shell::screens::home::auto_fill;

/// Rows shown while folded.
const FOLDED_SHELVES: usize = 4;

/// Distance to the bottom of the page from which the following recommendations are asked.
const LOAD_AHEAD: f32 = 600.0;

/// Recommendations received so far.
#[derive(Debug, Clone)]
pub struct HomeFeed {
    shelves: Vec<HomeShelf>,
    next: Option<String>,
    loading_more: bool,
    more_failed: bool,
}

impl AppShell {
    /// Loads the recommendations (once, or again with `force`).
    pub(in crate::shell) fn load_home(
        &mut self,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        if !force && matches!(self.browse.home, Some(View::Ready(_) | View::Loading)) {
            return;
        }
        self.browse.home = Some(View::Loading);
        let yt = self.services.ytmusic.clone();
        let asked = yt.clone();
        let task = cx.background_executor().spawn(async move { asked.home() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                // Signed in or out meanwhile: this answer is for the previous account.
                if !Arc::ptr_eq(&shell.services.ytmusic, &yt) {
                    return;
                }
                shell.browse.home = Some(match result {
                    Ok(HomePage { shelves, next }) => {
                        shell.catalog_shelves(&shelves, cx);
                        if shelves.is_empty() {
                            tracing::warn!("empty YouTube Music home page");
                        }
                        View::Ready(HomeFeed {
                            shelves,
                            next,
                            loading_more: false,
                            more_failed: false,
                        })
                    }
                    Err(e) => {
                        tracing::warn!("YouTube Music recommendations unavailable: {e}");
                        View::Failed(e.to_string())
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn catalog_shelves(
        &mut self,
        shelves: &[HomeShelf],
        cx: &mut Context<Self>,
    ) {
        // Covers of albums and artists are asked for by the cards that show them.
        for item in shelves.iter().flat_map(|s| &s.items) {
            if let HomeItem::Song(song) = item {
                self.catalog_songs(std::slice::from_ref(song), cx);
            }
        }
    }

    /// Called regularly: asks for the following page when the unfolded recommendations are
    /// scrolled near their end.
    pub(in crate::shell) fn scroll_home(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.screen != Screen::Home || !self.browse.home_expanded {
            return;
        }
        // The offset goes negative while scrolling down.
        let remaining = self.browse.scroll.max_offset().y + self.browse.scroll.offset().y;
        if remaining < px(LOAD_AHEAD) {
            self.load_more_home(cx);
        }
    }

    fn load_more_home(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(View::Ready(feed)) = &mut self.browse.home else {
            return;
        };
        if feed.loading_more || feed.more_failed {
            return;
        }
        let Some(token) = feed.next.clone() else {
            return;
        };
        feed.loading_more = true;
        cx.notify();
        let yt = self.services.ytmusic.clone();
        let asked = yt.clone();
        let task = cx.background_executor().spawn(async move { asked.home_more(&token) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if !Arc::ptr_eq(&shell.services.ytmusic, &yt) {
                    return;
                }
                if let Ok(page) = &result {
                    shell.catalog_shelves(&page.shelves, cx);
                }
                let Some(View::Ready(feed)) = &mut shell.browse.home else {
                    return;
                };
                feed.loading_more = false;
                match result {
                    Ok(page) => {
                        // A page bringing nothing ends the list, whatever token it gives.
                        feed.next = page.next.filter(|_| !page.shelves.is_empty());
                        feed.shelves.extend(page.shelves);
                    }
                    Err(e) => {
                        tracing::warn!("YouTube Music: more recommendations unavailable: {e}");
                        feed.more_failed = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn home_card_element(
        &self,
        index: usize,
        item: &HomeItem,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = ("home-reco", index);
        match item {
            HomeItem::Song(s) => {
                let video = s.video_id.clone();
                self.collection_card(
                    id,
                    &s.title,
                    &s.artist(),
                    s.thumbnail.as_deref(),
                    false,
                    cell,
                    move |this, cx| this.play_remote(&video, cx),
                    cx,
                )
            }
            HomeItem::Collection(c) => {
                let target = c.id.clone();
                self.collection_card(
                    id,
                    &c.title,
                    &c.subtitle,
                    c.thumbnail.as_deref(),
                    false,
                    cell,
                    move |this, cx| this.open_album(target.clone(), cx),
                    cx,
                )
            }
            HomeItem::Artist(a) => {
                let target = a.id.clone();
                self.collection_card(
                    id,
                    &a.name,
                    "YouTube Music",
                    a.thumbnail.as_deref(),
                    true,
                    cell,
                    move |this, cx| this.open_artist(target.clone(), cx),
                    cx,
                )
            }
        }
    }

    /// One row of cards per carousel while folded; every card of every carousel once
    /// unfolded. Nothing while loading or on failure.
    pub(in crate::shell) fn home_recommendations(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(View::Ready(feed)) = &self.browse.home else {
            return None;
        };
        if feed.shelves.is_empty() {
            return None;
        }
        let expanded = self.browse.home_expanded;
        let (cols, cell) = auto_fill(self.main_width, 180.0, 16.0);
        let shelves = if expanded { feed.shelves.len() } else { FOLDED_SHELVES };
        let mut index = 0;
        let mut rows: Vec<AnyElement> = Vec::new();
        for shelf in feed.shelves.iter().take(shelves) {
            let count = if expanded { shelf.items.len() } else { cols };
            let cards: Vec<AnyElement> = shelf
                .items
                .iter()
                .take(count)
                .map(|item| {
                    index += 1;
                    self.home_card_element(index, item, cell, cx)
                })
                .collect();
            let title = shelf.title.clone();
            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().flex().flex_wrap().gap(px(16.0)).children(cards))
                    .into_any_element(),
            );
        }
        let toggle = Button::new("home-reco-toggle")
            .label(if expanded { t!("home-reco-less") } else { t!("home-reco-more") })
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Ghost)
            .on_click(cx.listener(|this, _, _, cx| {
                this.browse.home_expanded = !this.browse.home_expanded;
                if let Some(View::Ready(feed)) = &mut this.browse.home {
                    feed.more_failed = false;
                }
                cx.notify();
            }));
        let status = if !expanded {
            None
        } else if feed.more_failed {
            Some(t!("home-reco-failed"))
        } else if feed.next.is_some() {
            Some(t!("home-reco-loading"))
        } else {
            Some(t!("home-reco-end"))
        };
        let secondary = cx.theme().colors.text_secondary.hsla();
        let footer = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .children(
                status.map(|text| div().text_size(px(13.0)).text_color(secondary).child(text)),
            )
            .when(feed.more_failed && expanded, |d| {
                d.child(
                    Button::new("home-reco-retry")
                        .label(t!("home-reco-retry"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Ghost)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(View::Ready(feed)) = &mut this.browse.home {
                                feed.more_failed = false;
                            }
                            this.load_more_home(cx);
                        })),
                )
            })
            .child(toggle);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(24.0))
                .children(rows)
                .child(footer)
                .into_any_element(),
        )
    }
}
