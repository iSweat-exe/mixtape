use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_theme::Color;

use crate::{ActiveTheme, ToHsla};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarSize {
    /// 22 px.
    Small,
    /// 28 px.
    #[default]
    Medium,
    /// 36 px.
    Large,
}

impl AvatarSize {
    /// (diamètre, taille du texte, pastille)
    fn dims(self) -> (f32, f32, f32) {
        match self {
            Self::Small => (22.0, 10.0, 8.0),
            Self::Medium => (28.0, 11.0, 9.0),
            Self::Large => (36.0, 13.0, 11.0),
        }
    }
}

/// Un ami : initiale, couleur et présence.
#[derive(Debug, Clone, PartialEq)]
pub struct Peer {
    pub name: SharedString,
    pub color: Color,
    /// `None` : présence inconnue (pas de pastille).
    pub online: Option<bool>,
    /// Photo de profil (fichier local), à la place de l'initiale.
    pub image: Option<std::path::PathBuf>,
}

impl Peer {
    pub fn new(name: impl Into<SharedString>, color: Color) -> Self {
        Self {
            name: name.into(),
            color,
            online: None,
            image: None,
        }
    }

    pub fn image(mut self, image: Option<std::path::PathBuf>) -> Self {
        self.image = image;
        self
    }

    pub fn online(mut self, online: bool) -> Self {
        self.online = Some(online);
        self
    }

    fn initial(&self) -> String {
        self.name
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default()
    }
}

/// Avatar rond avec initiale et pastille de présence.
#[derive(Debug, IntoElement)]
pub struct Avatar {
    peer: Peer,
    size: AvatarSize,
    custom: Option<f32>,
}

impl Avatar {
    pub fn new(peer: Peer) -> Self {
        Self {
            peer,
            size: AvatarSize::Medium,
            custom: None,
        }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Diamètre libre (ex. 32 px dans la barre latérale).
    pub fn diameter(mut self, px: f32) -> Self {
        self.custom = Some(px);
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (mut d, mut font, mut dot) = self.size.dims();
        if let Some(c) = self.custom {
            font *= c / d;
            // Pastille proportionnelle : 11 px sur un avatar de 110 px se perdait.
            dot = (dot * c / d).clamp(dot, 22.0);
            d = c;
        }
        // Centre de la pastille sur le cercle, à 45° en bas à droite (et non
        // dans le coin du carré, hors de l'avatar).
        let inset = d * 0.5 * (1.0 - std::f32::consts::FRAC_1_SQRT_2) - dot * 0.5;
        let offline = self.peer.online == Some(false);
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(d))
            .rounded_full()
            .bg(self.peer.color.hsla())
            .text_color(Color::rgb(0xF1, 0xEC, 0xE4).hsla())
            .text_size(px(font))
            .font_weight(FontWeight::SEMIBOLD)
            .when(offline, |a| a.opacity(0.55))
            .when(self.peer.image.is_none(), |a| a.child(self.peer.initial()))
            .when_some(self.peer.image.clone(), |a, path| {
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
            .when_some(self.peer.online, |a, online| {
                let color = if online {
                    theme.colors.success
                } else {
                    theme.colors.text_secondary
                };
                a.child(
                    div()
                        .absolute()
                        .right(px(inset))
                        .bottom(px(inset))
                        .size(px(dot))
                        .rounded_full()
                        .bg(color.hsla())
                        .when(dot < 16.0, |d| d.border_2())
                        .when(dot >= 16.0, |d| d.border_3())
                        .border_color(theme.colors.surface.hsla()),
                )
            })
    }
}

/// Pile d'avatars qui se chevauchent (30 % du diamètre), avec compteur « +n ».
#[derive(Debug, IntoElement)]
pub struct PresenceStack {
    peers: Vec<Peer>,
    max: usize,
    size: AvatarSize,
}

impl PresenceStack {
    pub fn new(peers: Vec<Peer>) -> Self {
        Self {
            peers,
            max: 3,
            size: AvatarSize::Small,
        }
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = max.max(1);
        self
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for PresenceStack {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (d, font, _) = self.size.dims();
        let overlap = px(-(d * 0.3));
        let ring = theme.colors.surface.hsla();
        let hidden = self.peers.len().saturating_sub(self.max);
        let ringed = |el: AnyElement, first: bool| {
            div()
                .flex()
                .flex_none()
                .rounded_full()
                .border_2()
                .border_color(ring)
                .when(!first, |d| d.ml(overlap))
                .child(el)
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .children(
                self.peers
                    .into_iter()
                    .take(self.max)
                    .enumerate()
                    .map(move |(i, p)| {
                        ringed(
                            Avatar::new(Peer { online: None, ..p })
                                .size(self.size)
                                .into_any_element(),
                            i == 0,
                        )
                    }),
            )
            .when(hidden > 0, |s| {
                s.child(ringed(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(d))
                        .rounded_full()
                        .bg(theme.colors.surface_raised.hsla())
                        .text_color(theme.colors.text_secondary.hsla())
                        .text_size(px(font))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("+{hidden}"))
                        .into_any_element(),
                    false,
                ))
            })
    }
}
