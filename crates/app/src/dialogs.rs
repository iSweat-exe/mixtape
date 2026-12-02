//! Dialogues des maquettes « Dialogues » (nouvelle playlist, ajout, partage,
//! palette, sortie audio, invitation, suppression, remplacement, thème reçu,
//! connexion à un service, mise à jour). Partagés par l'application et
//! l'atelier : chaque action passe par un seul rappel, [`Emit`].

use std::rc::Rc;

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::{
    Avatar, Button, ButtonSize, ButtonVariant, Cover, DialogFrame, Icon, OptionCard, Peer,
    TextField, checkbox, dialog_surface, select_box,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, icons};

use crate::demo::OutputKind;

/// Ce que l'utilisateur a fait dans un dialogue.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Close,
    /// Bouton principal.
    Confirm,
    /// Bouton secondaire autre qu'Annuler (« Passer la piste », « Essayer »).
    Secondary,
    /// Choix d'une option numérotée (couleur, playlist, sortie, résultat…).
    Pick(usize),
    /// Case cochée ou décochée (option numérotée).
    Toggle(usize),
    /// Bascule booléenne propre au dialogue (partagée, pour tous, Premium…).
    Set(bool),
    /// Copier ce texte dans le presse-papiers.
    Copy(String),
    /// Retirer le membre numéroté.
    Remove(usize),
    /// Inviter l'ami numéroté (index dans la liste d'amis).
    Invite(usize),
}

pub type Emit = Rc<dyn Fn(Event, &mut Window, &mut App)>;

pub(crate) fn on(emit: &Emit, ev: Event) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let emit = emit.clone();
    move |_, window, cx| emit(ev.clone(), window, cx)
}

/// Couleurs proposées pour une nouvelle playlist.
pub const SWATCHES: [Color; 7] = [
    Color::rgb(0xF0, 0xA2, 0x3B),
    Color::rgb(0xE7, 0x7B, 0x6B),
    Color::rgb(0x8F, 0xB8, 0xA8),
    Color::rgb(0x9D, 0xB7, 0xD9),
    Color::rgb(0xB9, 0xA6, 0xE0),
    Color::rgb(0xE8, 0xC2, 0x5A),
    Color::rgb(0xC9, 0xA2, 0x7E),
];

/// Deux initiales d'un nom (« Road trip Bretagne » → « RB »).
pub fn monogram(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let pick = match words.as_slice() {
        [] => return "?".into(),
        [one] => one.chars().take(2).collect::<String>(),
        [first, .., last] => {
            let mut s: String = first.chars().take(1).collect();
            s.extend(last.chars().take(1));
            s
        }
    };
    pick.to_uppercase()
}

fn label(text: String, cx: &App) -> Div {
    div()
        .text_size(px(13.0))
        .text_color(cx.theme().colors.text_secondary.hsla())
        .child(text)
}

fn cancel(emit: &Emit) -> Button {
    Button::new("dlg-cancel")
        .label(t!("dialog-cancel"))
        .variant(ButtonVariant::Secondary)
        .on_click(on(emit, Event::Close))
}

fn primary(id: &'static str, text: String, emit: &Emit) -> Button {
    Button::new(id)
        .label(text)
        .on_click(on(emit, Event::Confirm))
}

// ── Nouvelle playlist ─────────────────────────────────────────────────────

pub fn new_playlist(
    name: &Entity<InputState>,
    color: usize,
    shared: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    let value = name.read(cx).value().to_string();
    let swatch_ring = c.text_primary.hsla();
    let surface = c.surface_raised.hsla();
    DialogFrame::new("dlg-new-playlist")
        .title(t!("np-title"))
        .on_close(t!("dialog-close"), on(emit, Event::Close))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(14.0))
                .child(
                    Cover::new(monogram(&value), SWATCHES[color % SWATCHES.len()])
                        .size(px(70.0))
                        .radius(px(10.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(px(6.0))
                        .child(label(t!("np-name"), cx))
                        .child(TextField::new(name)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(label(t!("np-color"), cx))
                .child(
                    div()
                        .flex()
                        .gap(px(9.0))
                        .children(SWATCHES.iter().enumerate().map(|(i, sw)| {
                            let on_it = i == color;
                            div()
                                .id(("swatch", i))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.0))
                                .rounded_full()
                                .cursor_pointer()
                                .when(on_it, |d| d.border_2().border_color(swatch_ring))
                                .on_click(on(emit, Event::Pick(i)))
                                .child(
                                    div()
                                        .size(px(if on_it { 20.0 } else { 26.0 }))
                                        .rounded_full()
                                        .bg(sw.hsla())
                                        .when(on_it, |d| d.border_1().border_color(surface)),
                                )
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    div().flex_1().child(
                        OptionCard::new("np-shared", t!("np-shared"))
                            .description(t!("np-shared-body"))
                            .selected(shared)
                            .on_click(on(emit, Event::Set(true))),
                    ),
                )
                .child(
                    div().flex_1().child(
                        OptionCard::new("np-local", t!("np-local"))
                            .description(t!("np-local-body"))
                            .selected(!shared)
                            .on_click(on(emit, Event::Set(false))),
                    ),
                ),
        )
        .footer(cancel(emit))
        .footer(primary("np-create", t!("np-create"), emit).disabled(value.trim().is_empty()))
}

// ── Ajouter à une playlist ────────────────────────────────────────────────

/// Une playlist proposée : monogramme, couleur, titre, détail.
#[derive(Debug, Clone)]
pub struct PlaylistChoice {
    pub monogram: String,
    pub color: Color,
    pub title: String,
    pub meta: String,
}

pub fn add_to_playlist(
    track: &str,
    query: &Entity<InputState>,
    choices: &[PlaylistChoice],
    checked: &[bool],
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    let filter = query.read(cx).value().to_lowercase();
    let count = checked.iter().filter(|b| **b).count();
    let hover = c.text_primary.alpha(0.04);
    let rows = choices
        .iter()
        .enumerate()
        .filter(|(_, p)| filter.is_empty() || p.title.to_lowercase().contains(&filter))
        .map(|(i, p)| {
            let on_it = checked.get(i).copied().unwrap_or(false);
            div()
                .id(("atp-row", i))
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .when(on_it, |d| d.bg(c.accent.alpha(0.1)))
                .when(!on_it, |d| d.hover(move |s| s.bg(hover)))
                .on_click(on(emit, Event::Toggle(i)))
                .child(checkbox(on_it, cx))
                .child(
                    Cover::new(p.monogram.clone(), p.color)
                        .size(px(30.0))
                        .radius(px(6.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(p.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(p.meta.clone()),
                        ),
                )
        })
        .collect::<Vec<_>>();
    DialogFrame::new("dlg-add-to-playlist")
        .title(t!("atp-title"))
        .subtitle(track.to_owned())
        .child(TextField::new(query).icon(IconName::Search))
        .child(
            div()
                .id("atp-new")
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_dashed()
                .border_color(c.text_primary.alpha(0.16))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(on(emit, Event::Secondary))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded(px(6.0))
                        .bg(c.text_primary.alpha(0.05))
                        .text_color(c.accent.hsla())
                        .child(Icon::new(IconName::Plus).size(px(16.0))),
                )
                .child(div().text_size(px(14.0)).child(t!("np-title"))),
        )
        .child(
            div()
                .id("atp-list")
                .flex()
                .flex_col()
                .gap(px(2.0))
                .max_h(px(260.0))
                .overflow_y_scroll()
                .children(rows),
        )
        .footer(cancel(emit))
        .footer(primary("atp-confirm", t!("atp-confirm", count = count), emit).disabled(count == 0))
}

// ── Partager une playlist ─────────────────────────────────────────────────

/// Membre affiché dans le dialogue de partage : (pair, rôle, retirable).
pub type ShareMember = (Peer, String, bool);

pub fn share_playlist(
    title: &str,
    link: &str,
    expiry: &str,
    role: &str,
    members: &[ShareMember],
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let field_col = |id: &'static str, title: String, value: &str| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(6.0))
            .child(label(title, cx))
            .child(select_box(id, value.to_owned(), cx))
    };
    DialogFrame::new("dlg-share")
        .title(t!("share-title", title = title.to_owned()))
        .on_close(t!("dialog-close"), on(emit, Event::Close))
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .h(px(40.0))
                        .px(px(12.0))
                        .rounded(px(8.0))
                        .bg(c.surface.alpha(0.7))
                        .border_1()
                        .border_color(c.text_primary.alpha(0.08))
                        .font_family(theme.typography.font_mono.clone())
                        .text_size(px(13.0))
                        .child(link.to_owned()),
                )
                .child(
                    Button::new("share-copy")
                        .label(t!("share-copy"))
                        .icon(IconName::Copy)
                        .on_click(on(emit, Event::Copy(link.to_owned()))),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(field_col("share-expiry", t!("share-expiry"), expiry))
                .child(field_col("share-role", t!("share-role"), role)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .pt(px(14.0))
                .border_t_1()
                .border_color(c.text_primary.alpha(0.07))
                .child(label(t!("share-members", count = members.len()), cx))
                .children(
                    members
                        .iter()
                        .enumerate()
                        .map(|(i, (peer, role, removable))| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    Avatar::new(Peer {
                                        online: None,
                                        ..peer.clone()
                                    })
                                    .diameter(26.0),
                                )
                                .child(div().flex_1().text_size(px(14.0)).child(peer.name.clone()))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(role.clone()),
                                )
                                .child(div().w(px(22.0)).when(*removable, |d| {
                                    d.child(
                                        mixtape_ui::components::IconButton::new(
                                            ("share-remove", i),
                                            IconName::Close,
                                            t!("share-remove"),
                                        )
                                        .size(px(22.0), px(14.0))
                                        .on_click(on(emit, Event::Remove(i))),
                                    )
                                }))
                        }),
                ),
        )
}

// ── Palette de commandes ──────────────────────────────────────────────────

pub fn palette(
    query: &Entity<InputState>,
    playlists: &[PlaylistChoice],
    selected: usize,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let q = query.read(cx).value().to_string();
    let kbd = |text: String| {
        div()
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(c.text_primary.alpha(0.12))
            .font_family(theme.typography.font_mono.clone())
            .text_size(px(11.0))
            .text_color(c.text_secondary.hsla())
            .child(text)
    };
    let heading = |text: String| {
        div()
            .px(px(12.0))
            .pt(px(10.0))
            .pb(px(6.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.text_secondary.hsla())
            .child(text.to_uppercase())
    };
    let hover = c.text_primary.alpha(0.05);
    let row = |id: usize, lead: AnyElement, text: String, active: bool| {
        div()
            .id(("palette-row", id))
            .flex()
            .items_center()
            .gap(px(12.0))
            .h(px(40.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .when(active, |d| d.bg(c.accent.alpha(0.14)))
            .when(!active, |d| d.hover(move |s| s.bg(hover)))
            .on_click(on(emit, Event::Pick(id)))
            .child(lead)
            .child(div().flex_1().truncate().text_size(px(14.0)).child(text))
            .when(active, |d| {
                d.child(
                    div()
                        .font_family(theme.typography.font_mono.clone())
                        .text_size(px(11.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("key-enter")),
                )
            })
    };
    let action_icon = |icon: IconName| {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .rounded(px(6.0))
            .bg(c.text_primary.alpha(0.05))
            .text_color(c.text_secondary.hsla())
            .child(Icon::new(icon).size(px(14.0)))
            .into_any_element()
    };
    let n = playlists.len();
    dialog_surface(cx)
        .id("dlg-palette")
        .gap(px(0.0))
        .p(px(0.0))
        .w(px(560.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(16.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(c.text_primary.alpha(0.07))
                .child(
                    div()
                        .flex_1()
                        .child(TextField::new(query).icon(IconName::Search)),
                )
                .child(kbd(t!("key-escape"))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .p(px(8.0))
                .when(n > 0, |d| d.child(heading(t!("palette-playlists"))))
                .children(playlists.iter().enumerate().map(|(i, p)| {
                    row(
                        i,
                        Cover::new(p.monogram.clone(), p.color)
                            .size(px(26.0))
                            .radius(px(6.0))
                            .into_any_element(),
                        p.title.clone(),
                        i == selected,
                    )
                }))
                .child(heading(t!("palette-actions")))
                .child(row(
                    n,
                    action_icon(IconName::Plus),
                    t!("palette-create", query = q.clone()),
                    selected == n,
                ))
                .child(row(
                    n + 1,
                    action_icon(IconName::Search),
                    t!("palette-search", query = q),
                    selected == n + 1,
                )),
        )
}

// ── Sortie audio ──────────────────────────────────────────────────────────

pub fn audio_output(
    outputs: &[OutputKind],
    selected: usize,
    normalize: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    DialogFrame::new("dlg-output")
        .title(t!("out-title"))
        .on_close(t!("dialog-close"), on(emit, Event::Close))
        .children_rows(outputs, selected, emit)
        .child(
            div()
                .id("out-normalize")
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(on(emit, Event::Set(!normalize)))
                .child(checkbox(normalize, cx))
                .child(div().text_size(px(14.0)).child(t!("out-normalize"))),
        )
}

trait OutputRows {
    fn children_rows(self, outputs: &[OutputKind], selected: usize, emit: &Emit) -> Self;
}

impl OutputRows for DialogFrame {
    fn children_rows(mut self, outputs: &[OutputKind], selected: usize, emit: &Emit) -> Self {
        for (i, k) in outputs.iter().enumerate() {
            let (icon, title, sub) = match k {
                OutputKind::Speakers => (
                    IconName::Monitor,
                    t!("out-speakers"),
                    t!("out-speakers-sub"),
                ),
                OutputKind::Headphones => (
                    IconName::Headphones,
                    t!("out-headphones"),
                    t!("out-headphones-sub", battery = 80),
                ),
                OutputKind::Hdmi => (IconName::Speaker, t!("out-hdmi"), t!("out-hdmi-sub")),
            };
            self = self.child(
                OptionCard::new(("out", i), title)
                    .description(sub)
                    .leading(Icon::new(icon).size(px(16.0)))
                    .selected(i == selected)
                    .on_click(on(emit, Event::Pick(i))),
            );
        }
        self
    }
}

// ── Invitation reçue ──────────────────────────────────────────────────────

/// Invitation à une playlist partagée.
#[derive(Debug, Clone)]
pub struct Invitation {
    pub from: String,
    pub playlist: String,
    pub monogram: String,
    pub color: Color,
    pub tracks: u32,
    pub members: u32,
    pub role: String,
}

pub fn invitation(inv: &Invitation, emit: &Emit, cx: &App) -> impl IntoElement {
    let c = &cx.theme().colors;
    dialog_surface(cx)
        .id("dlg-invite")
        .relative()
        .overflow_hidden()
        .child(
            mixtape_ui::glow::halo(inv.color, 0.28, 460.0, 360.0)
                .top(px(-160.0))
                .left(px(-140.0)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(
                    Cover::new(inv.monogram.clone(), inv.color)
                        .size(px(62.0))
                        .radius(px(10.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .child(t!(
                                    "invite-title",
                                    name = inv.from.clone(),
                                    playlist = inv.playlist.clone()
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!(
                                    "invite-meta",
                                    tracks = inv.tracks,
                                    members = inv.members,
                                    role = inv.role.clone()
                                )),
                        ),
                ),
        )
        .child(
            div()
                .text_size(px(14.0))
                .line_height(relative(1.5))
                .child(t!("invite-body")),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(12.0))
                .pt(px(36.0))
                .child(
                    Button::new("invite-decline")
                        .label(t!("invite-decline"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(on(emit, Event::Close)),
                )
                .child(primary("invite-join", t!("invite-join"), emit)),
        )
}

// ── Confirmation destructive ──────────────────────────────────────────────

pub fn delete_playlist(
    title: &str,
    others: usize,
    for_all: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    DialogFrame::new("dlg-delete")
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.0))
                        .rounded(px(10.0))
                        .bg(c.danger.alpha(0.14))
                        .text_color(c.danger.hsla())
                        .child(Icon::new(IconName::Trash).size(px(18.0))),
                )
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .child(t!("delete-title", title = title.to_owned())),
                ),
        )
        .child(
            OptionCard::new("delete-all", t!("delete-for-all"))
                .description(t!("delete-for-all-body", count = others))
                .danger(true)
                .selected(for_all)
                .on_click(on(emit, Event::Set(true))),
        )
        .child(
            OptionCard::new("delete-me", t!("delete-for-me"))
                .description(t!("delete-for-me-body"))
                .danger(true)
                .selected(!for_all)
                .on_click(on(emit, Event::Set(false))),
        )
        .footer(cancel(emit))
        .footer(
            Button::new("delete-confirm")
                .label(if for_all {
                    t!("delete-confirm-all")
                } else {
                    t!("delete-confirm-me")
                })
                .variant(ButtonVariant::Danger)
                .on_click(on(emit, Event::Confirm)),
        )
}

// ── Remplacement d'une piste indisponible ─────────────────────────────────

/// Une version d'un titre sur un service.
#[derive(Debug, Clone)]
pub struct Version {
    pub provider: ProviderId,
    /// « Premium requis » ou « 94 % ».
    pub note: String,
    pub title: String,
    pub artist: String,
    pub duration: String,
}

pub fn replace_track(
    original: &Version,
    candidate: &Version,
    remember: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let card = |v: &Version, chosen: bool| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(4.0))
            .p(px(14.0))
            .rounded(px(10.0))
            .when(chosen, |d| {
                d.bg(c.accent.alpha(0.08))
                    .border_1()
                    .border_color(c.accent.alpha(0.6))
            })
            .when(!chosen, |d| d.bg(c.surface.alpha(0.6)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(icons::service_icon(v.provider))
                    .child(format!(
                        "{} · {}",
                        crate::shell::provider_label(v.provider),
                        v.note
                    )),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(v.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format!("{} ·", v.artist))
                    .child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .when(chosen, |d| d.text_color(c.success.hsla()))
                            .child(v.duration.clone()),
                    ),
            )
    };
    DialogFrame::new("dlg-replace")
        .title(t!("replace-title"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(card(original, false))
                .child(
                    div()
                        .text_color(c.text_secondary.hsla())
                        .child(Icon::new(IconName::ChevronRight).size(px(18.0))),
                )
                .child(card(candidate, true)),
        )
        .child(
            div()
                .id("replace-remember")
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(on(emit, Event::Set(!remember)))
                .child(checkbox(remember, cx))
                .child(div().text_size(px(14.0)).child(t!("replace-remember"))),
        )
        .footer(
            Button::new("replace-skip")
                .label(t!("replace-skip"))
                .variant(ButtonVariant::Secondary)
                .on_click(on(emit, Event::Secondary)),
        )
        .footer(primary("replace-use", t!("replace-use"), emit))
}

// ── Thème reçu d'un ami ───────────────────────────────────────────────────

/// Thème proposé par un ami.
#[derive(Debug, Clone)]
pub struct SharedTheme {
    pub from: String,
    pub name: String,
    pub dark: bool,
    pub contrast: f64,
    pub image: String,
    pub size: String,
    pub swatches: [Color; 4],
    /// Deux couleurs du dégradé d'aperçu (haut, bas).
    pub gradient: (Color, Color),
}

pub fn theme_received(theme_in: &SharedTheme, emit: &Emit, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let mono = theme.typography.font_mono.clone();
    let line = |content: AnyElement| {
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(14.0))
            .text_color(c.text_primary.alpha(0.85))
            .child(content)
    };
    let contrast = format!("{:.1}", theme_in.contrast).replace('.', &t!("decimal-separator"));
    dialog_surface(cx)
        .id("dlg-theme")
        .flex_row()
        .gap(px(0.0))
        .p(px(0.0))
        .overflow_hidden()
        .min_h(px(320.0))
        .child(
            div()
                .flex()
                .flex_col()
                .justify_end()
                .gap(px(10.0))
                .w(px(224.0))
                .p(px(18.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme_in.gradient.0.hsla(), 0.0),
                    linear_color_stop(theme_in.gradient.1.hsla(), 1.0),
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .children(theme_in.swatches.iter().map(|s| {
                            div()
                                .size(px(24.0))
                                .rounded(px(6.0))
                                .bg(s.hsla())
                                .border_1()
                                .border_color(white().opacity(0.12))
                        })),
                )
                .child(
                    div()
                        .text_size(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(white())
                        .child(theme_in.name.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(10.0))
                .p(px(24.0))
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .mb(px(4.0))
                        .child(t!(
                            "theme-shared-title",
                            name = theme_in.from.clone(),
                            theme = theme_in.name.clone()
                        )),
                )
                .child(line(
                    div()
                        .child(t!(
                            "theme-shared-kind",
                            kind = if theme_in.dark {
                                t!("theme-kind-dark")
                            } else {
                                t!("theme-kind-light")
                            },
                            contrast = contrast
                        ))
                        .into_any_element(),
                ))
                .child(line(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(t!("theme-shared-image"))
                        .child(div().font_family(mono).child(theme_in.image.clone()))
                        .child(format!(", {}", theme_in.size))
                        .into_any_element(),
                ))
                .child(line(
                    div().child(t!("theme-shared-safe")).into_any_element(),
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(10.0))
                        .child(
                            Button::new("theme-ignore")
                                .label(t!("theme-shared-ignore"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(emit, Event::Close)),
                        )
                        .child(
                            Button::new("theme-try")
                                .label(t!("theme-shared-try"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(emit, Event::Secondary)),
                        )
                        .child(primary("theme-install", t!("theme-shared-install"), emit)),
                ),
        )
}

// ── Connexion à un service ────────────────────────────────────────────────

pub fn connect_spotify(premium: bool, emit: &Emit, cx: &App) -> impl IntoElement {
    let c = &cx.theme().colors;
    dialog_surface(cx)
        .id("dlg-connect")
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.0))
                        .rounded(px(10.0))
                        .bg(cx.theme().providers.spotify.alpha(0.12))
                        .child(icons::service_icon_sized(ProviderId::Spotify, 22.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .child(t!("connect-sp-title")),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!("connect-sp-sub")),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(
                    div().flex_1().child(
                        OptionCard::new("connect-premium", t!("connect-premium"))
                            .description(t!("connect-premium-body"))
                            .without_radio()
                            .selected(premium)
                            .on_click(on(emit, Event::Set(true))),
                    ),
                )
                .child(
                    div().flex_1().child(
                        OptionCard::new("connect-free", t!("connect-free"))
                            .description(t!("connect-free-body"))
                            .without_radio()
                            .selected(!premium)
                            .on_click(on(emit, Event::Set(false))),
                    ),
                ),
        )
        .child(
            div()
                .pt(px(52.0))
                .text_size(px(13.0))
                .text_color(c.text_secondary.hsla())
                .child(t!("connect-unofficial")),
        )
}

// ── Mise à jour prête ─────────────────────────────────────────────────────

pub fn update_ready(version: &str, position: &str, emit: &Emit, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    div()
        .flex()
        .items_start()
        .gap(px(14.0))
        .w(px(424.0))
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(c.surface_raised.mix(c.text_primary, 0.04).hsla())
        .border_1()
        .border_color(c.text_primary.alpha(0.1))
        .shadow_lg()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(38.0))
                .rounded(px(9.0))
                .bg(c.success.alpha(0.14))
                .text_color(c.success.hsla())
                .child(Icon::new(IconName::Check).size(px(18.0))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .gap(px(5.0))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .child(t!("update-version"))
                        .child(
                            div()
                                .font_family(theme.typography.font_mono.clone())
                                .child(version.to_owned()),
                        )
                        .child(t!("update-ready")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(relative(1.5))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("update-body", position = position.to_owned())),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            Button::new("update-later")
                                .label(t!("update-later"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(emit, Event::Close)),
                        )
                        .child(
                            div()
                                .id("update-restart")
                                .flex()
                                .items_center()
                                .h(px(32.0))
                                .px(px(14.0))
                                .rounded(px(6.0))
                                .bg(c.success.hsla())
                                .text_color(c.on_accent.hsla())
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .on_click(on(emit, Event::Confirm))
                                .child(t!("update-restart")),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::monogram;

    #[test]
    fn monograms() {
        assert_eq!(monogram("Road trip Bretagne"), "RB");
        assert_eq!(monogram("soir"), "SO");
        assert_eq!(monogram("  "), "?");
        assert_eq!(monogram("été chaud"), "ÉC");
    }
}
