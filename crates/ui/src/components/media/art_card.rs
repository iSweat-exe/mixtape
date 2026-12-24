//! Cover card of the library: playlists and the pinned "Liked songs".
//!
//! Resting, the card is calm: art at its natural size, no play button, thumbnails fanned in
//! a tight accordion. On hover it lifts by 8 px, its shadow deepens, the art zooms in
//! slowly, the play button rises into place with a bounce, and the accordion opens up.
//!
//! GPUI has no CSS masks, rotated images or backdrop blur, so those are rebuilt:
//! - the art fade-out is a stack of gradients in the card's own base color (exact, since
//!   what lies under the art is that uniform color);
//! - the zoom and the rounded clip are one `paint_image` call (`mask` ≠ `image` bounds);
//! - the tilted thumbnails are baked on the CPU (see [`crate::tilt`]).

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_motion::{fade, interact, spring};
use mixtape_theme::Color;

use crate::assets::IconName;
use crate::components::{Icon, Peer};
use crate::render::scrim;
use crate::render::tilt::{self, Thumb};
use crate::{ActiveTheme, ToHsla};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type Decorate = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div> + 'static>;

/// Card layout: playlist (portrait) or pinned liked songs (landscape, with thumbnails).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtCardKind {
    Playlist,
    Liked,
}

impl ArtCardKind {
    /// Size of the mockup this layout comes from.
    pub fn reference(self) -> (f32, f32) {
        match self {
            Self::Playlist => (320.0, 420.0),
            Self::Liked => (480.0, 356.0),
        }
    }

    /// Height of the art, in the mockup: below it, the card is plain dark.
    fn art_height(self) -> f32 {
        match self {
            Self::Playlist => 340.0,
            Self::Liked => 322.0,
        }
    }

    /// (right, top) of the play button, in the mockup.
    fn play_at(self) -> (f32, f32) {
        match self {
            Self::Playlist => (20.0, 208.0),
            Self::Liked => (22.0, 146.0),
        }
    }

    /// How much the art grows on hover (1.0 + this).
    fn zoom(self) -> f32 {
        match self {
            Self::Playlist => 0.06,
            Self::Liked => 0.05,
        }
    }
}

/// Last line of the card.
pub enum ArtCardFooter {
    /// Stacked avatars, a presence dot and its label ("1 online").
    Presence { peers: Vec<Peer>, dot: Hsla, label: SharedString },
    /// An icon (any element) and a label ("On this device").
    Note { icon: Option<AnyElement>, label: SharedString },
}

impl fmt::Debug for ArtCardFooter {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            Self::Presence { peers, label, .. } => f
                .debug_struct("Presence")
                .field("peers", &peers.len())
                .field("label", label)
                .finish(),
            Self::Note { label, .. } => f.debug_struct("Note").field("label", label).finish(),
        }
    }
}

/// Cover card with hover animations (see the module doc).
#[derive(IntoElement)]
pub struct ArtCard {
    id: ElementId,
    kind: ArtCardKind,
    style: StyleRefinement,
    size: (f32, f32),
    image: Option<PathBuf>,
    monogram: SharedString,
    color: Color,
    eyebrow: Option<(IconName, SharedString)>,
    title: SharedString,
    meta: Vec<(Option<IconName>, SharedString)>,
    footer: Option<ArtCardFooter>,
    thumbs: Vec<PathBuf>,
    on_click: Option<ClickHandler>,
    on_play: Option<ClickHandler>,
    decorate: Option<Decorate>,
}

impl fmt::Debug for ArtCard {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("ArtCard")
            .field("id", &self.id)
            .field("title", &self.title)
            .finish()
    }
}

impl ArtCard {
    pub fn new(
        id: impl Into<ElementId>,
        kind: ArtCardKind,
        title: impl Into<SharedString>,
    ) -> Self {
        let (w, h) = kind.reference();
        Self {
            id: id.into(),
            kind,
            style: StyleRefinement::default(),
            size: (w, h),
            image: None,
            monogram: SharedString::default(),
            color: Color::rgb(0x2A, 0x2A, 0x2E),
            eyebrow: None,
            title: title.into(),
            meta: Vec::new(),
            footer: None,
            thumbs: Vec::new(),
            on_click: None,
            on_play: None,
            decorate: None,
        }
    }

    /// Outer size, in pixels. The inner measurements follow (see
    /// [`ArtCardKind::reference`]).
    pub fn size(
        mut self,
        width: f32,
        height: f32,
    ) -> Self {
        self.size = (width.max(120.0), height.max(120.0));
        self
    }

    /// Art; without it, the color and the monogram take its place.
    pub fn image(
        mut self,
        image: Option<PathBuf>,
    ) -> Self {
        self.image = image;
        self
    }

    pub fn placeholder(
        mut self,
        monogram: impl Into<SharedString>,
        color: Color,
    ) -> Self {
        self.monogram = monogram.into();
        self.color = color;
        self
    }

    /// Small caption above the title ("Pinned").
    pub fn eyebrow(
        mut self,
        icon: IconName,
        text: impl Into<SharedString>,
    ) -> Self {
        self.eyebrow = Some((icon, text.into()));
        self
    }

    /// An item of the info line ("11 tracks", "23 min").
    pub fn meta(
        mut self,
        icon: Option<IconName>,
        text: impl Into<SharedString>,
    ) -> Self {
        self.meta.push((icon, text.into()));
        self
    }

    pub fn footer(
        mut self,
        footer: ArtCardFooter,
    ) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Covers fanned out at the bottom right (`Liked` layout), oldest first, at most 3.
    pub fn thumbs(
        mut self,
        thumbs: Vec<PathBuf>,
    ) -> Self {
        self.thumbs = thumbs.into_iter().take(3).collect();
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// The play button, shown on hover.
    pub fn on_play(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_play = Some(Box::new(handler));
        self
    }

    /// Access to the underlying element (right click, tooltip). `on_hover` is taken.
    pub fn decorate(
        mut self,
        f: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static,
    ) -> Self {
        self.decorate = Some(Box::new(f));
        self
    }
}

impl Styled for ArtCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn lerp(
    a: f32,
    b: f32,
    t: f32,
) -> f32 {
    a + (b - a) * t
}

/// What lies under the art, and the color its fade-out dissolves into.
fn base() -> Hsla {
    rgb(0x0d0d0e).into()
}

impl RenderOnce for ArtCard {
    #[allow(clippy::too_many_lines, reason = "one card, layer by layer")]
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let kind = self.kind;
        let (w, h) = self.size;
        let (ref_w, ref_h) = kind.reference();
        let (kx, ky) = (w / ref_w, h / ref_h);
        // Text and spacing follow the smaller axis; boxes (art height, play position) follow
        // their own axis.
        let k = kx.min(ky);
        let radius = (32.0 * k).clamp(18.0, 32.0);
        let art_h = (kind.art_height() * ky).round();

        // Motion: all of it hangs on the raw hover state, each value with its own curve.
        let motion = interact(&self.id, window, cx);
        let target = f32::from(u8::from(motion.hovered));
        let key =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let lift = fade(key("lift"), target, 300, window, cx);
        let zoom = fade(key("zoom"), target, 420, window, cx);
        let play_alpha = fade(key("play-alpha"), target, 200, window, cx);
        // Springs with a bounce: the button settles after overshooting, the accordion too.
        let play_rise = spring(key("play-rise"), target, 320, 0.6, window, cx);
        let fan = spring(key("fan"), target, 340, 0.64, window, cx);
        let play_id = key("play");
        let play_motion = interact(&play_id, window, cx);

        if kind == ArtCardKind::Liked {
            tilt::warm(&self.thumbs, fan_thumb(k), window.scale_factor());
        }

        let theme = cx.theme();
        let c = &theme.colors;
        let on_accent = c.on_accent.hsla();
        let base = base();
        let white_a = |a: f32| white().opacity(a);

        // Card shadow: `0 24px 48px -20px` at rest, `0 32px 56px -22px` when lifted.
        let shadow = BoxShadow {
            color: black().opacity(lerp(0.75, 0.80, lift)),
            offset: point(px(0.0), px(lerp(24.0, 32.0, lift) * k)),
            blur_radius: px(lerp(48.0, 56.0, lift) * k),
            spread_radius: px(-lerp(20.0, 22.0, lift) * k),
            inset: false,
        };

        let mut visual = div()
            .relative()
            .size_full()
            .top(px(-8.0 * lift))
            .rounded(px(radius))
            .overflow_hidden()
            .bg(base)
            .shadow(vec![shadow]);

        // --- Art -------------------------------------------------------------------------
        let all_corners = Corners {
            top_left: px(radius),
            top_right: px(radius),
            bottom_right: px(0.0),
            bottom_left: px(0.0),
        };
        match self.image.clone() {
            Some(path) => {
                let grow = kind.zoom() * zoom;
                visual = visual.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, cx| {
                            let Some(Ok(data)) =
                                window.use_asset::<ImgResourceLoader>(&Resource::from(path), cx)
                            else {
                                return;
                            };
                            let dims = data.size(0);
                            let (iw, ih) = (dims.width.0 as f32, dims.height.0 as f32);
                            let (bw, bh) =
                                (f32::from(bounds.size.width), f32::from(bounds.size.height));
                            if iw <= 0.0 || ih <= 0.0 {
                                return;
                            }
                            // `object-fit: cover`, then zoomed around the center.
                            let cover = (bw / iw).max(bh / ih) * (1.0 + grow);
                            let (dw, dh) = (iw * cover, ih * cover);
                            let image_bounds = Bounds {
                                origin: point(
                                    bounds.origin.x + px((bw - dw) / 2.0),
                                    bounds.origin.y + px((bh - dh) / 2.0),
                                ),
                                size: size(px(dw), px(dh)),
                            };
                            if grow <= 0.0005 {
                                let _ = window.paint_image(
                                    bounds,
                                    image_bounds,
                                    all_corners,
                                    data,
                                    0,
                                    false,
                                );
                                return;
                            }
                            // While zooming, GPUI would round the crop of a cropped image to
                            // whole texels on every frame: the zoom would step instead of
                            // glide. An image drawn whole is only stretched (smooth), so
                            // the body is drawn whole, clipped by rectangles; only the two
                            // rounded top corners, which a rectangle cannot clip, use the
                            // cropped draw (a sub-pixel apart from the body).
                            let corner = radius.ceil() + 1.0;
                            let rect = |x: f32, y: f32, w: f32, h: f32| ContentMask {
                                bounds: Bounds {
                                    origin: point(bounds.origin.x + px(x), bounds.origin.y + px(y)),
                                    size: size(px(w.max(0.0)), px(h.max(0.0))),
                                },
                            };
                            let whole = |window: &mut Window, mask: ContentMask<Pixels>| {
                                window.with_content_mask(Some(mask), |window| {
                                    let _ = window.paint_image(
                                        image_bounds,
                                        image_bounds,
                                        Corners::default(),
                                        data.clone(),
                                        0,
                                        false,
                                    );
                                });
                            };
                            whole(window, rect(0.0, corner, bw, bh - 2.0 * corner));
                            whole(window, rect(corner, 0.0, bw - 2.0 * corner, corner));
                            whole(window, rect(corner, bh - corner, bw - 2.0 * corner, corner));
                            let corners = [
                                (0.0, 0.0),
                                (bw - corner, 0.0),
                                (0.0, bh - corner),
                                (bw - corner, bh - corner),
                            ];
                            for (x, y) in corners {
                                window.with_content_mask(
                                    Some(rect(x, y, corner, corner)),
                                    |window| {
                                        let _ = window.paint_image(
                                            bounds,
                                            image_bounds,
                                            all_corners,
                                            data.clone(),
                                            0,
                                            false,
                                        );
                                    },
                                );
                            }
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(art_h)),
                );
            }
            None => {
                let tint = self.color.mix(Color::BLACK, 0.5);
                visual = visual.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(art_h))
                        .rounded(px(radius))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(linear_gradient(
                            135.0,
                            linear_color_stop(self.color.mix(Color::BLACK, 0.15).hsla(), 0.0),
                            linear_color_stop(tint.hsla(), 1.0),
                        ))
                        .text_color(on_accent)
                        .text_size(px((w * 0.3).round()))
                        .font_weight(FontWeight::BOLD)
                        .child(self.monogram.clone()),
                );
            }
        }

        // --- Fade-out: the art dissolves into the card's dark color, along a smooth curve ----
        // (`scrim`: one band per pixel, so it starts and ends with no visible edge).
        let fade_top = (art_h * 0.42).round();
        let fade_bounds_height = art_h - fade_top;
        visual = visual.child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, cx| {
                    scrim::paint_fade_down(window, cx, bounds, base, 1.0, scrim::smootherstep);
                },
            )
            .absolute()
            .left_0()
            .top(px(fade_top))
            .w_full()
            .h(px(fade_bounds_height)),
        );

        // --- Inner ring ------------------------------------------------------------------
        visual = visual.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(px(radius))
                .border_1()
                .border_color(white_a(0.14)),
        );

        // --- Texts -----------------------------------------------------------------------
        let text_size = |v: f32, min: f32| px((v * k).max(min).round());
        let line = |v: f32, min: f32| px((v * k).max(min).round());
        let meta_row = div()
            .flex()
            .gap(px((12.0 * k).round()))
            .text_size(text_size(13.0, 11.5))
            .line_height(line(18.0, 15.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(white_a(if kind == ArtCardKind::Liked { 0.74 } else { 0.76 }))
            .children(self.meta.into_iter().map(|(icon, text)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px((6.0 * k).round()))
                    .children(icon.map(|i| Icon::new(i).size(px((14.0 * k).max(12.0).round()))))
                    .child(text)
            }));
        let footer = self.footer.map(|footer| {
            let row = div()
                .flex()
                .items_center()
                .gap(px((8.0 * k).round()))
                .h(px((22.0 * k).max(18.0).round()))
                .text_size(text_size(13.0, 11.5))
                .line_height(line(18.0, 15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(white_a(0.54));
            match footer {
                ArtCardFooter::Presence { peers, dot, label } => {
                    let d = (22.0 * k).max(18.0).round();
                    let ring = rgb(0x1b1b1d);
                    let stack = div().flex().items_center().mr(px((4.0 * k).round())).children(
                        peers.into_iter().take(4).enumerate().map(|(i, peer)| {
                            let initial: String = peer
                                .name
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().collect())
                                .unwrap_or_default();
                            div()
                                .relative()
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(d))
                                .when(i > 0, |a| a.ml(px(-(6.0 * k).round())))
                                .rounded_full()
                                .bg(peer.color.hsla())
                                .text_color(Color::rgb(0xF1, 0xEC, 0xE4).hsla())
                                .text_size(px((d * 0.45).round()))
                                .when(peer.image.is_none(), |a| a.child(initial))
                                .when_some(peer.image.clone(), |a, path| {
                                    a.child(
                                        img(path)
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .size_full()
                                            .rounded_full()
                                            .object_fit(ObjectFit::Cover),
                                    )
                                })
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(-2.0))
                                        .left(px(-2.0))
                                        .size(px(d + 4.0))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(ring),
                                )
                        }),
                    );
                    row.child(stack)
                        .child(
                            div().flex_none().size(px((6.0 * k).max(5.0))).rounded_full().bg(dot),
                        )
                        .child(label)
                }
                ArtCardFooter::Note { icon, label } => row
                    .when_some(icon, |r, icon| r.child(div().mr(px(-2.0)).child(icon)))
                    .child(label),
            }
        });
        let title = div()
            .min_w_0()
            .truncate()
            .text_size(text_size(if kind == ArtCardKind::Liked { 36.0 } else { 24.0 }, 16.0))
            .line_height(line(if kind == ArtCardKind::Liked { 44.0 } else { 30.0 }, 22.0))
            .font_weight(FontWeight::BOLD)
            .child(self.title.clone());
        let eyebrow = self.eyebrow.map(|(icon, text)| {
            div()
                .flex()
                .items_center()
                .gap(px((6.0 * k).round()))
                .text_size(text_size(12.0, 10.5))
                .line_height(line(16.0, 14.0))
                .font_weight(FontWeight::BOLD)
                .text_color(white_a(0.54))
                .child(Icon::new(icon).size(px((13.0 * k).max(11.0).round())))
                .child(text.to_uppercase())
        });
        let texts = match kind {
            ArtCardKind::Playlist => div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .px(px((20.0 * k).round()))
                .pb(px((18.0 * k).round()))
                .flex()
                .flex_col()
                .gap(px((8.0 * k).round()))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px((12.0 * k).round()))
                        .child(div().min_w_0().flex().flex_col().children(eyebrow).child(title))
                        .child(meta_row),
                )
                .children(footer),
            ArtCardKind::Liked => {
                // Leaves room, on the right, for the fan of thumbnails.
                let room = if self.thumbs.is_empty() { 0.0 } else { 178.0 * k };
                div()
                    .absolute()
                    .left(px((22.0 * k).round()))
                    .bottom(px((18.0 * k).round()))
                    .max_w(px((w - 22.0 * k - room - 8.0 * k).max(80.0)))
                    .flex()
                    .flex_col()
                    .gap(px((14.0 * k).round()))
                    .child(div().min_w_0().flex().flex_col().children(eyebrow).child(title))
                    .child(meta_row)
                    .children(footer)
            }
        };
        visual = visual.child(texts.text_color(white()));

        // --- Thumbnails (Liked) ----------------------------------------------------------
        if kind == ArtCardKind::Liked && !self.thumbs.is_empty() {
            let thumbs = self.thumbs.clone();
            visual = visual.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| paint_fan(&thumbs, bounds, (w, h), k, fan, window),
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        }

        // --- Play button -----------------------------------------------------------------
        let (play_right, play_top) = kind.play_at();
        let kp = k.max(0.8);
        // Entrance: 85 % → 100 % size and a 14 px rise, with the bounce of `play_rise`; then
        // the button's own hover (+8 %) and press (-5 %).
        let scale = (0.85 + 0.15 * play_rise)
            * (1.0 + 0.08 * play_motion.hover)
            * (1.0 - 0.05 * play_motion.press);
        let side = 60.0 * kp * scale;
        let center_x = w - play_right * k - 30.0 * kp;
        let center_y = play_top * ky + 30.0 * kp + (1.0 - play_rise) * 14.0 * kp;
        let armed = target > 0.0 && play_alpha > 0.35;
        let has_play = self.on_play.is_some();
        let play = div()
            .id(play_id)
            .absolute()
            .left(px(center_x - side / 2.0))
            .top(px(center_y - side / 2.0))
            .size(px(side))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(22.0 * kp * scale))
            .bg(black().opacity(0.56))
            .text_color(white())
            .opacity(play_alpha)
            .shadow(vec![BoxShadow {
                color: black().opacity(0.6),
                offset: point(px(0.0), px(14.0 * kp)),
                blur_radius: px(28.0 * kp),
                spread_radius: px(-12.0 * kp),
                inset: false,
            }])
            .when(armed, |d| d.cursor_pointer())
            .child(
                svg()
                    .path(IconName::PlayRounded.path())
                    .size(px(24.0 * kp * scale))
                    .flex_none()
                    .text_color(white()),
            );
        let play = play_motion
            .attach(play)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when_some(self.on_play.filter(|_| armed), |d, handler| {
                d.on_click(move |ev, window, cx| {
                    cx.stop_propagation();
                    handler(ev, window, cx);
                })
            });
        // Without a play action there is no button at all.
        if has_play {
            visual = visual.child(play);
        }

        // --- Root: fixed hit area (the lifting card moves, the hover target does not) -------
        let mut root = div().id(self.id);
        root.style().refine(&self.style);
        motion
            .attach(root)
            .relative()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .cursor_pointer()
            .when_some(self.on_click, |d, handler| d.on_click(handler))
            .when_some(self.decorate, |d, f| f(d))
            .child(visual)
    }
}

/// Size of a thumbnail of the fan (whole pixels: a window resize must not bake new sprites
/// for every fraction of a pixel).
fn fan_thumb(k: f32) -> Thumb {
    Thumb {
        width: (60.0 * k).round(),
        height: (76.0 * k).round(),
        radius: (14.0 * k).round(),
    }
}

/// Paints the fan of thumbnails: left and right ones tilted, the middle one raised. At rest
/// they sit close together; with `fan` at 1 they open up and tilt further.
fn paint_fan(
    thumbs: &[PathBuf],
    bounds: Bounds<Pixels>,
    (w, h): (f32, f32),
    k: f32,
    fan: f32,
    window: &mut Window,
) {
    let count = thumbs.len().min(3);
    let scale = window.scale_factor();
    let thumb = fan_thumb(k);
    // The 140 × 96 box of the mockup, 30 px from the right and 12 px from the bottom.
    let box_left = w - (30.0 + 140.0) * k;
    let box_top = h - (12.0 + 96.0) * k;
    // Left edge of each thumbnail in the box; fewer than three are re-centered.
    let first = match count {
        3 => 4.0,
        2 => 22.0,
        _ => 40.0,
    };
    for (i, path) in thumbs.iter().take(count).enumerate() {
        // Left, middle or right of the fan.
        let (dx, dy, tilt) = match (count, i) {
            (3, 0) | (2, 0) => (-8.0 * fan, 0.0, -9.0 - 4.0 * fan),
            (3, 2) | (2, 1) => (8.0 * fan, 0.0, 9.0 + 4.0 * fan),
            _ => (0.0, -5.0 - 5.0 * fan, 0.0),
        };
        let left = first + 36.0 * i as f32;
        let center = point(
            bounds.origin.x + px(box_left + (left + dx) * k + thumb.width / 2.0),
            bounds.origin.y + px(box_top + (12.0 + dy) * k + thumb.height / 2.0),
        );
        match tilt::baked(path, thumb, tilt, scale) {
            Some(sprite) => {
                let sprite_bounds = Bounds {
                    origin: point(
                        center.x - px(sprite.width / 2.0),
                        center.y - px(sprite.height / 2.0),
                    ),
                    size: size(px(sprite.width), px(sprite.height)),
                };
                let _ = window.paint_image(
                    sprite_bounds,
                    sprite_bounds,
                    Corners::default(),
                    sprite.image,
                    0,
                    false,
                );
            }
            None => {
                // Unreadable image: a plain tile keeps the fan's shape.
                let tile = Bounds {
                    origin: point(
                        center.x - px(thumb.width / 2.0),
                        center.y - px(thumb.height / 2.0),
                    ),
                    size: size(px(thumb.width), px(thumb.height)),
                };
                window.paint_quad(fill(tile, rgb(0x2a2a2e)).corner_radii(px(thumb.radius)));
            }
        }
    }
}
