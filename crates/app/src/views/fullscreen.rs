//! Fullscreen player (the "Player · lyrics" mockup): large cover, controls, and on
//! the right synced lyrics, queue or credits. Shared by the app and the workshop,
//! like the dialogs.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::{
    Cover, Icon, IconButton, Peer, PlayToggle, PresenceStack, Segmented, Slider, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::motion::{RiseSpec, Slot, rise_on};
use mixtape_ui::{ActiveTheme, IconName, ToHsla, glow, icons};

use crate::lyrics::{self, Body, Credit, Line, Lyrics};
use crate::views::lyric_wave;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullTab {
    Lyrics,
    Queue,
    Credits,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerEvent {
    Close,
    Tab(FullTab),
    Seek(f32),
    Toggle,
    Previous,
    Next,
    Shuffle,
    Repeat,
    Like,
    /// Play the numbered track of the queue.
    PlayQueue(usize),
    /// Seek to this position (click on a lyric line), in ms.
    SeekMs(u64),
    /// Volume, from 0 to 1.
    Volume(f32),
}

pub type PlayerEmit = Rc<dyn Fn(PlayerEvent, &mut Window, &mut App)>;

/// What the fullscreen player displays.
#[derive(Debug, Clone)]
pub struct FullView {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub provider: ProviderId,
    pub fallback_from: Option<ProviderId>,
    pub monogram: String,
    pub color: Color,
    pub image: Option<PathBuf>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub playing: bool,
    /// Player volume, from 0 to 1.
    pub volume: f32,
    pub liked: bool,
    pub shuffle: bool,
    pub repeat: bool,
    /// Lyrics, with their source to credit.
    pub lyrics: LyricsView,
    /// Upcoming tracks: (index in the queue, title, artist, duration).
    pub upcoming: Vec<(usize, String, String, u64)>,
    pub session: Vec<Peer>,
    /// "Reduce motion": lyrics without animated scrolling.
    pub still: bool,
    /// Blurred cover as background (absent: color halos).
    pub backdrop: Option<Backdrop>,
    /// Side of the cover, depending on the window height.
    pub cover_size: f32,
    /// Height reserved at the top (title bar drawn over the player).
    pub top_inset: f32,
}

/// Blurred cover as the player background, and the previous one during the fade.
#[derive(Debug, Clone)]
pub struct Backdrop {
    pub current: std::sync::Arc<RenderImage>,
    pub previous: Option<std::sync::Arc<RenderImage>>,
    pub generation: u64,
    /// Continuously animated image (audio visualizer): no fade or previous image.
    pub live: bool,
}

/// Side of the cover for a window of this height: it takes the room left by the
/// title, controls and volume, between 300 and 620 px.
pub fn cover_size_for(window_height: f32) -> f32 {
    (window_height - 510.0).clamp(300.0, 620.0)
}

fn on(
    emit: &PlayerEmit,
    ev: PlayerEvent,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let emit = emit.clone();
    move |_, window, cx| emit(ev, window, cx)
}

/// Lyrics to display.
#[derive(Debug, Clone, PartialEq)]
pub enum LyricsView {
    Loading,
    /// Shared: the player redraws several times per second.
    Ready(Arc<Lyrics>),
    Missing,
    Failed(String),
}

impl LyricsView {
    /// Lyrics whose words are timestamped: the player redraws continuously.
    pub fn is_word_synced(&self) -> bool {
        matches!(self, Self::Ready(l) if l.word_synced())
    }
}

/// Current line: the last one whose start has passed.
pub fn active_line(
    lyrics: &[Line],
    position_ms: u64,
) -> Option<usize> {
    lyrics.iter().rposition(|l| l.start_ms <= position_ms)
}

fn service_line(
    view: &FullView,
    cx: &App,
) -> Div {
    let c = &cx.theme().colors;
    div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .text_size(px(12.5))
        .text_color(c.text_secondary.hsla())
        .child(icons::service_icon(view.provider))
        .child(match view.fallback_from {
            Some(origin) => t!(
                "player-via-fallback",
                service = crate::shell::provider_label(view.provider),
                origin = crate::shell::provider_label(origin)
            ),
            None => crate::shell::provider_label(view.provider),
        })
}

pub fn full_player(
    view: &FullView,
    tab: FullTab,
    emit: &PlayerEmit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let mono = theme.typography.font_mono.clone();
    let ratio = if view.duration_ms > 0 {
        view.position_ms.min(view.duration_ms) as f32 / view.duration_ms as f32
    } else {
        0.0
    };
    let dim = c.text_primary.alpha(0.7);
    let seek = emit.clone();
    let volume = emit.clone();

    // New track: the cover then the title rise in turn.
    let track_key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&view.title, &view.artist).hash(&mut h);
        h.finish()
    };
    let slot = |index| Slot { scope: "full-track", key: track_key, index };
    let spec = RiseSpec {
        base_ms: 0.0,
        step_ms: 70.0,
        duration_ms: 460.0,
        distance: 22.0,
    };
    let left = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(view.cover_size))
        .gap(px(14.0))
        .child(rise_on(
            spec,
            slot(0),
            div()
                .shadow(vec![BoxShadow {
                    color: view.color.alpha(0.35),
                    offset: point(px(0.0), px(20.0)),
                    blur_radius: px(70.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
                .rounded(px(18.0))
                .child(
                    Cover::new(view.monogram.clone(), view.color)
                        .size(px(view.cover_size))
                        .radius(px(18.0))
                        .image(view.image.clone()),
                ),
            0.0,
            cx,
        ))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .pt(px(10.0))
                .child(rise_on(
                    spec,
                    slot(1),
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .gap(px(4.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(26.0))
                                .font_weight(FontWeight::BOLD)
                                .child(view.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(16.0))
                                .text_color(c.text_primary.alpha(0.78))
                                .child(view.artist.clone()),
                        )
                        .child(service_line(view, cx)),
                    0.0,
                    cx,
                ))
                .child(
                    div().pt(px(26.0)).child(
                        IconButton::new("full-like", IconName::Heart, t!("player-like"))
                            .ripple()
                            .active(view.liked)
                            .on_click(on(emit, PlayerEvent::Like)),
                    ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .pt(px(8.0))
                .child(
                    Slider::new("full-seek", ratio).emphasized(true).thumb_always(true).on_change(
                        move |v: &f32, window, cx| seek(PlayerEvent::Seek(*v), window, cx),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .font_family(mono.clone())
                        .text_size(px(11.0))
                        .text_color(c.text_secondary.hsla())
                        .child(format_duration(view.position_ms))
                        .child(format_duration(view.duration_ms)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(34.0))
                .pt(px(12.0))
                .child(
                    IconButton::new("full-shuffle", IconName::Shuffle, t!("player-shuffle"))
                        .size(px(40.0), px(18.0))
                        .color(dim)
                        .active(view.shuffle)
                        .on_click(on(emit, PlayerEvent::Shuffle)),
                )
                .child(
                    IconButton::new("full-prev", IconName::Previous, t!("player-previous"))
                        .size(px(40.0), px(20.0))
                        .color(c.text_primary.hsla())
                        .on_click(on(emit, PlayerEvent::Previous)),
                )
                .child(
                    PlayToggle::new(
                        "full-play",
                        60.0,
                        view.playing,
                        if view.playing { t!("player-pause") } else { t!("player-play") },
                    )
                    .glow(c.accent.alpha(0.45))
                    .on_click(on(emit, PlayerEvent::Toggle)),
                )
                .child(
                    IconButton::new("full-next", IconName::Next, t!("player-next"))
                        .size(px(40.0), px(20.0))
                        .color(c.text_primary.hsla())
                        .on_click(on(emit, PlayerEvent::Next)),
                )
                .child(
                    IconButton::new("full-repeat", IconName::Repeat, t!("player-repeat"))
                        .size(px(40.0), px(18.0))
                        .color(dim)
                        .active(view.repeat)
                        .on_click(on(emit, PlayerEvent::Repeat)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(40.0))
                .pt(px(4.0))
                .child(Icon::new(IconName::Volume).size(px(16.0)).color(c.text_primary.alpha(0.7)))
                .child(div().flex_1().child(Slider::new("full-volume", view.volume).on_change(
                    move |v: &f32, window, cx| volume(PlayerEvent::Volume(*v), window, cx),
                ))),
        );

    let right: AnyElement = match tab {
        FullTab::Lyrics => lyrics_panel(view, emit, cx).into_any_element(),
        FullTab::Queue => queue_panel(view, emit, cx).into_any_element(),
        FullTab::Credits => credits_panel(view, cx).into_any_element(),
    };

    let tab_index = match tab {
        FullTab::Lyrics => 0,
        FullTab::Queue => 1,
        FullTab::Credits => 2,
    };
    let top = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(40.0))
        .pt(px(24.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(46.0))
                .rounded_full()
                .border_1()
                .border_color(c.text_primary.alpha(0.12))
                .bg(c.surface.alpha(0.4))
                .child(
                    IconButton::new("full-close", IconName::ChevronDown, t!("full-close"))
                        .size(px(44.0), px(20.0))
                        .round()
                        .color(c.text_primary.hsla())
                        .on_click(on(emit, PlayerEvent::Close)),
                ),
        )
        .child(
            Segmented::new("full-tabs", tab_index)
                .segment(t!("full-lyrics"), on(emit, PlayerEvent::Tab(FullTab::Lyrics)))
                .segment(t!("nav-queue"), on(emit, PlayerEvent::Tab(FullTab::Queue)))
                .segment(t!("full-credits"), on(emit, PlayerEvent::Tab(FullTab::Credits))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(38.0))
                .px(px(14.0))
                .rounded_full()
                .border_1()
                .border_color(c.text_primary.alpha(0.12))
                .text_size(px(13.0))
                .when(view.session.is_empty(), |d| d.invisible())
                .child(PresenceStack::new(view.session.clone()).max(2))
                .child(t!("player-session", count = view.session.len() + 1)),
        );

    let footer = (tab == FullTab::Lyrics).then(|| lyrics_footer(view, cx)).flatten();
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        // The background also covers the title bar area, drawn on top.
        .pt(px(view.top_inset))
        .bg(c.surface.mix(Color::BLACK, 0.25).hsla())
        .map(|d| match &view.backdrop {
            // The cover itself, blurred and veiled, covers the whole screen.
            Some(b) => {
                let fill = |image: std::sync::Arc<RenderImage>| {
                    img(image).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Cover)
                };
                let top: AnyElement = if view.still || b.live {
                    fill(b.current.clone()).into_any_element()
                } else {
                    fill(b.current.clone())
                        .with_animation(
                            ("full-backdrop", b.generation as usize),
                            Animation::new(Duration::from_millis(700)),
                            |el, t| el.opacity(t),
                        )
                        .into_any_element()
                };
                d.children(b.previous.clone().map(fill)).child(top).child(
                    div().absolute().top_0().left_0().size_full().bg(linear_gradient(
                        180.0,
                        linear_color_stop(hsla(0.0, 0.0, 0.0, 0.42), 0.0),
                        linear_color_stop(hsla(0.0, 0.0, 0.0, 0.62), 1.0),
                    )),
                )
            }
            None => d
                .child(
                    glow::halo(view.color, 0.38, 1100.0, 1000.0).top(px(-160.0)).left(px(-260.0)),
                )
                .child(
                    glow::halo(c.accent, 0.08, 1000.0, 700.0).bottom(px(-380.0)).right(px(-300.0)),
                ),
        })
        .child(top)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .items_center()
                // Cover and lyrics form a block centred on the screen.
                .justify_center()
                .gap(px(80.0))
                .px(px(48.0))
                .pb(px(24.0))
                .child(left)
                .child(div().min_w_0().w(px(RIGHT_WIDTH)).h_full().child(right)),
        )
        .when_some(footer, |d, footer| {
            d.child(
                div()
                    .absolute()
                    .bottom(px(22.0))
                    .right(px(40.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(footer),
            )
        })
}

/// Width of the lyrics, queue or credits column.
const RIGHT_WIDTH: f32 = 600.0;

/// Vertical gap between two lyric lines (a 33 px line + the space).
const LYRIC_STEP: f32 = 61.0;
const LYRIC_SIZE: f32 = 33.0;
const LYRIC_ACTIVE_SIZE: f32 = 40.0;

fn lyrics_panel(
    view: &FullView,
    emit: &PlayerEmit,
    cx: &App,
) -> Div {
    let c = &cx.theme().colors;
    let message = |title: String, body: String| {
        div()
            .flex()
            .flex_col()
            .justify_center()
            .h_full()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(28.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c.text_primary.alpha(0.5))
                    .child(title),
            )
            .child(div().text_size(px(14.0)).text_color(c.text_secondary.hsla()).child(body))
    };
    let lyrics = match &view.lyrics {
        LyricsView::Ready(l) => l,
        LyricsView::Missing => {
            return message(t!("full-no-lyrics"), t!("full-no-lyrics-body"));
        }
        LyricsView::Loading => return message(t!("full-lyrics-loading"), String::new()),
        LyricsView::Failed(e) => {
            return message(t!("full-lyrics-failed"), e.clone());
        }
    };
    let lines: &[Line] = match &lyrics.body {
        Body::Synced(lines) if !lines.is_empty() => lines,
        Body::Synced(_) => {
            return message(t!("full-no-lyrics"), t!("full-no-lyrics-body"));
        }
        Body::Plain(text) => {
            return div()
                .id("plain-lyrics")
                .flex()
                .flex_col()
                .h_full()
                .max_w(px(560.0))
                .py(px(40.0))
                .gap(px(10.0))
                .overflow_y_scroll()
                .children(text.iter().map(|line| {
                    div()
                        .min_h(px(14.0))
                        .text_size(px(24.0))
                        .line_height(relative(1.25))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c.text_primary.alpha(0.82))
                        .child(line.clone())
                }))
                .into_any_element()
                .into_div();
        }
    };
    let active = active_line(lines, view.position_ms);
    let first = active.map_or(0, |a| a.saturating_sub(2));
    // The window has shifted by one line: start one line lower and move back up.
    let shifted = active.is_some_and(|a| a >= 2);
    let animate = !view.still;
    let duration = Duration::from_millis(520);
    let key = active.map_or(0, |a| a + 1);
    let (bright, dim) = (c.text_primary, c.text_primary.alpha(0.36));
    let hover = c.text_primary.alpha(0.72);
    let rows = lines
        .iter()
        .enumerate()
        .skip(first)
        .take(6)
        .map(|(i, line)| {
            let on = Some(i) == active;
            // Line that just ended: it drops back to normal size.
            let leaving = active.is_some_and(|a| a > 0 && i == a - 1);
            let row = div()
                .id(("lyric", i))
                .line_height(relative(1.18))
                .font_weight(FontWeight::BOLD)
                .cursor_pointer()
                .text_size(px(if on { LYRIC_ACTIVE_SIZE } else { LYRIC_SIZE }))
                .text_color(if on { bright.hsla() } else { dim })
                .when(!on, |d| d.hover(move |s| s.text_color(hover)))
                .on_click(on_seek(emit, line.start_ms));
            // Word by word: each word fills as it is sung. The line that just ended
            // keeps its words, so the last fall completes.
            let row = if (on || leaving) && !line.words.is_empty() {
                row.child(word_flow(line, view.position_ms, view.still, bright.hsla(), dim))
            } else {
                // Instrumental breather.
                row.child(if line.text.is_empty() { "♪".to_owned() } else { line.text.clone() })
            };
            if animate && (on || leaving) {
                let ease = ease_out_quint();
                row.with_animation(
                    SharedString::from(format!("lyric-{i}-{key}")),
                    Animation::new(duration),
                    move |el, t| {
                        let t = ease(t);
                        let p = if on { t } else { 1.0 - t };
                        el.text_size(px(LYRIC_SIZE + (LYRIC_ACTIVE_SIZE - LYRIC_SIZE) * p))
                            .text_color(bright.alpha(0.36 + 0.64 * p))
                    },
                )
                .into_any_element()
            } else {
                row.into_any_element()
            }
        })
        .collect::<Vec<_>>();
    let column = div().relative().flex().flex_col().gap(px(22.0)).children(rows);
    let column: AnyElement = if animate && shifted {
        let ease = ease_out_quint();
        column
            .with_animation(("lyrics-scroll", key), Animation::new(duration), move |el, t| {
                el.top(px((1.0 - ease(t)) * LYRIC_STEP))
            })
            .into_any_element()
    } else {
        column.into_any_element()
    };
    div().flex().flex_col().justify_center().h_full().max_w(px(560.0)).child(column)
}

/// A line's words: each fills from a soft edge as it is sung and lifts for a moment,
/// so a wave runs along the line.
/// "Reduce motion": a word lights up at once, without movement.
fn word_flow(
    line: &Line,
    position_ms: u64,
    still: bool,
    bright: Hsla,
    dim: Hsla,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .children(line.words.iter().map(|w| word_el(w, position_ms, still, bright, dim)))
}

/// Maximum lift of a sung word, in pixels.
const WAVE_LIFT: f32 = 4.0;
/// Width of the soft edge, in em of the body size.
const FEATHER_EM: f32 = 0.75;
/// Average character width, in em (estimate, to size the edge).
const CHAR_EM: f32 = 0.58;

/// A word: dim before, bright after (it then inherits the line's color, which fades
/// with it). While it is sung, the bright text covers it with layers clipped further
/// and further along: a seamless gradient. Edge spaces stay outside the word, so the
/// edge does not drag into the white.
fn word_el(
    word: &lyrics::Word,
    position_ms: u64,
    still: bool,
    bright: Hsla,
    dim: Hsla,
) -> Div {
    let full = word.text.as_str();
    let body = full.trim();
    let lead = &full[..full.len() - full.trim_start().len()];
    let tail = &full[full.trim_end().len()..];
    let progress = word.progress(position_ms);
    let (progress, rise) = if still {
        (f32::from(progress > 0.0), 0.0)
    } else {
        (progress, lyric_wave::lift(word.start_ms, word.end(), position_ms))
    };
    let spacer = |text: &str| {
        div()
            .flex_none()
            .whitespace_nowrap()
            .when(!text.is_empty(), |d| d.child(text.to_owned()))
    };
    let text = SharedString::from(body.to_owned());
    let base = div().flex_none().whitespace_nowrap().relative();
    let body_el = if progress <= 0.0 {
        base.text_color(dim).child(text)
    } else if progress >= 1.0 {
        base.child(text)
    } else if still {
        base.text_color(bright).child(text)
    } else {
        let width = body.chars().count().max(1) as f32 * CHAR_EM * LYRIC_ACTIVE_SIZE;
        let feather = FEATHER_EM * LYRIC_ACTIVE_SIZE / width;
        let layers = lyric_wave::layers(progress, feather).into_iter().map(|l| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(relative(l.edge))
                .overflow_hidden()
                .text_color(Hsla { a: l.alpha, ..bright })
                .child(div().whitespace_nowrap().child(text.clone()))
        });
        base.text_color(dim).child(text.clone()).children(layers)
    };
    div()
        .flex()
        .flex_none()
        .relative()
        .when(rise > 0.0, |d| d.top(px(-WAVE_LIFT * rise)))
        .child(spacer(lead))
        .child(body_el)
        .child(spacer(tail))
}

/// Lyrics credit. Unison requires "Lyrics from Unison · submitted by …" with both
/// parts linked; LRCLIB is simply cited.
fn lyrics_footer(
    view: &FullView,
    cx: &App,
) -> Option<AnyElement> {
    let LyricsView::Ready(l) = &view.lyrics else {
        return None;
    };
    let c = &cx.theme().colors;
    match &l.credit {
        Credit::None => None,
        Credit::Lrclib => {
            let key = match &l.body {
                Body::Plain(_) => "full-lyrics-source-plain",
                _ if l.word_synced() => "full-lyrics-source-words",
                _ => "full-lyrics-source",
            };
            Some(div().child(t!(key, service = "LRCLIB".to_owned())).into_any_element())
        }
        Credit::Unison { video_id, submitter } => {
            let (soft, strong) = (c.text_primary.alpha(0.75), c.text_primary.hsla());
            let link = |id: &'static str, text: String, url: Option<String>| {
                let el = div().id(id).child(text);
                match url {
                    Some(url) => el
                        .cursor_pointer()
                        .underline()
                        .text_color(soft)
                        .hover(move |s| s.text_color(strong))
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .into_any_element(),
                    None => el.into_any_element(),
                }
            };
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(link(
                        "unison-credit",
                        "Lyrics from Unison".to_owned(),
                        Some(video_id.as_deref().map_or_else(
                            || "https://unison.betterlyrics.org".to_owned(),
                            lyrics::unison_song_url,
                        )),
                    ))
                    .children(submitter.as_ref().map(|s| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child("·")
                            .child("submitted by")
                            .child(link(
                                "unison-submitter",
                                s.name.clone(),
                                Some(lyrics::unison_curator_url(&s.key_id)),
                            ))
                    }))
                    .into_any_element(),
            )
        }
    }
}

fn on_seek(
    emit: &PlayerEmit,
    ms: u64,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    on(emit, PlayerEvent::SeekMs(ms))
}

/// Wraps an element in a `div` (branches of `lyrics_panel`).
trait IntoDiv {
    fn into_div(self) -> Div;
}

impl IntoDiv for AnyElement {
    fn into_div(self) -> Div {
        div().h_full().child(self)
    }
}

fn queue_panel(
    view: &FullView,
    emit: &PlayerEmit,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let c = &theme.colors;
    let hover = c.text_primary.alpha(0.06);
    let body = if view.upcoming.is_empty() {
        div()
            .text_size(px(16.0))
            .text_color(c.text_secondary.hsla())
            .child(t!("full-queue-empty"))
    } else {
        div().flex().flex_col().gap(px(2.0)).children(view.upcoming.iter().take(9).map(
            |(index, title, artist, duration)| {
                div()
                    .id(("full-queue", *index))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(on(emit, PlayerEvent::PlayQueue(*index)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(17.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(artist.clone()),
                            ),
                    )
                    .child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(format_duration(*duration)),
                    )
            },
        ))
    };
    div()
        .flex()
        .flex_col()
        .justify_center()
        .h_full()
        .max_w(px(560.0))
        .gap(px(14.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.text_secondary.hsla())
                .child(t!("full-up-next").to_uppercase()),
        )
        .child(body)
}

fn credits_panel(
    view: &FullView,
    cx: &App,
) -> Div {
    let c = &cx.theme().colors;
    let row = |label: String, value: String| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text_secondary.hsla())
                    .child(label.to_uppercase()),
            )
            .child(div().text_size(px(22.0)).font_weight(FontWeight::SEMIBOLD).child(value))
    };
    div()
        .flex()
        .flex_col()
        .justify_center()
        .h_full()
        .gap(px(24.0))
        .child(row(t!("credits-title"), view.title.clone()))
        .child(row(t!("credits-artist"), view.artist.clone()))
        .when_some(view.album.clone(), |d, a| d.child(row(t!("credits-album"), a)))
        .child(row(t!("credits-source"), crate::shell::provider_label(view.provider)))
        .child(row(t!("credits-duration"), format_duration(view.duration_ms)))
}

#[cfg(test)]
mod tests {
    use super::{active_line, word_el};
    use crate::lyrics::{Line, Word};

    fn line(
        start_ms: u64,
        text: &str,
    ) -> Line {
        Line { start_ms, end_ms: None, text: text.into(), words: Vec::new() }
    }

    #[test]
    fn active_lyric_line() {
        let l = vec![line(1000, "a"), line(5000, "b")];
        assert_eq!(active_line(&l, 0), None);
        assert_eq!(active_line(&l, 1000), Some(0));
        assert_eq!(active_line(&l, 9000), Some(1));
    }

    #[test]
    fn words_fill_as_they_are_sung() {
        let word = Word { text: "word ".into(), start_ms: 1_000, end_ms: Some(2_000) };
        // Before, during, after: the progress reads directly on the word.
        assert_eq!(word.progress(999), 0.0);
        assert!((word.progress(1_250) - 0.25).abs() < 1e-6);
        assert_eq!(word.progress(2_000), 1.0);
        // The three states build without panicking (dim, half-filled, bright).
        let (bright, dim) = (mixtape_ui::gpui::white(), mixtape_ui::gpui::black());
        for ms in [900, 1_500, 2_300] {
            let _ = word_el(&word, ms, false, bright, dim);
            let _ = word_el(&word, ms, true, bright, dim);
        }
    }
}
