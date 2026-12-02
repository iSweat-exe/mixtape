use std::fmt;
use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_core::ProviderId;
use mixtape_theme::Color;

use crate::components::{Cover, Equalizer, Peer, PresenceStack, format_duration};
use crate::{ActiveTheme, ToHsla, icons};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackState {
    #[default]
    Rest,
    /// Montré survolé (atelier) ; en usage normal le survol est géré par GPUI.
    Hover,
    Selected,
    Playing,
    /// Introuvable sur les services de l'utilisateur.
    Unavailable,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Ligne d'un titre : numéro ou égaliseur, pochette, titre, artiste, amis, service, durée.
/// Colonnes 28 · 40 · 1fr · auto · 56, hauteur 56 px.
#[derive(IntoElement)]
pub struct TrackRow {
    id: ElementId,
    index: usize,
    title: SharedString,
    artist: SharedString,
    provider: ProviderId,
    duration_ms: u64,
    cover: (SharedString, Color),
    image: Option<PathBuf>,
    peers: Vec<Peer>,
    state: TrackState,
    on_click: Option<ClickHandler>,
}

impl fmt::Debug for TrackRow {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("TrackRow")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl TrackRow {
    pub fn new(
        id: impl Into<ElementId>,
        index: usize,
        title: impl Into<SharedString>,
        artist: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            index,
            title: title.into(),
            artist: artist.into(),
            provider: ProviderId::YtMusic,
            duration_ms: 0,
            cover: (SharedString::default(), Color::rgb(0x8F, 0xB8, 0xA8)),
            image: None,
            peers: Vec::new(),
            state: TrackState::Rest,
            on_click: None,
        }
    }

    pub fn provider(
        mut self,
        provider: ProviderId,
    ) -> Self {
        self.provider = provider;
        self
    }

    pub fn duration_ms(
        mut self,
        ms: u64,
    ) -> Self {
        self.duration_ms = ms;
        self
    }

    pub fn cover(
        mut self,
        monogram: impl Into<SharedString>,
        color: Color,
    ) -> Self {
        self.cover = (monogram.into(), color);
        self
    }

    /// Pochette en cache, affichée à la place du monogramme.
    pub fn image(
        mut self,
        image: Option<PathBuf>,
    ) -> Self {
        self.image = image;
        self
    }

    pub fn peers(
        mut self,
        peers: Vec<Peer>,
    ) -> Self {
        self.peers = peers;
        self
    }

    pub fn state(
        mut self,
        state: TrackState,
    ) -> Self {
        self.state = state;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for TrackRow {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let playing = self.state == TrackState::Playing;
        let hover_bg = c.text_primary.alpha(0.05);
        let bg = match self.state {
            TrackState::Hover => hover_bg,
            TrackState::Selected => c.accent.alpha(0.10),
            TrackState::Playing => c.accent.alpha(0.14),
            _ => transparent_black(),
        };
        let title_color = if playing { c.now_playing.hsla() } else { c.text_primary.hsla() };
        let mono = theme.typography.font_mono.clone();

        div()
            .id(self.id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .h(px(56.0))
            .px(px(12.0))
            .rounded(px(10.0))
            .bg(bg)
            .when(playing, |r| r.border_1().border_color(c.accent.alpha(0.25)))
            .when(self.state == TrackState::Unavailable, |r| r.opacity(0.45))
            .when(self.state == TrackState::Rest, move |r| r.hover(move |s| s.bg(hover_bg)))
            .when_some(self.on_click, |r, h| r.cursor_pointer().on_click(h))
            .child(
                div()
                    .w(px(28.0))
                    .flex()
                    .flex_none()
                    .justify_center()
                    .text_color(c.text_secondary.hsla())
                    .font_family(mono.clone())
                    .text_size(px(12.0))
                    .child(if playing {
                        Equalizer::new("row-eq").into_any_element()
                    } else {
                        (self.index + 1).to_string().into_any_element()
                    }),
            )
            .child(Cover::new(self.cover.0, self.cover.1).size(px(40.0)).image(self.image))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(if playing {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(title_color)
                            .child(self.title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(self.artist),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(px(12.0))
                    .when(!self.peers.is_empty(), |d| {
                        d.child(PresenceStack::new(self.peers).max(3))
                    })
                    .child(icons::service_icon(self.provider)),
            )
            .child(
                div()
                    .w(px(56.0))
                    .flex()
                    .flex_none()
                    .justify_end()
                    .font_family(mono)
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format_duration(self.duration_ms)),
            )
    }
}
