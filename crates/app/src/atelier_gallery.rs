//! Atelier, suite : les dialogues (maquettes « Dialogues »), les menus
//! contextuels dans tous leurs contextes et états, et le lecteur plein écran.
//! Les dialogues sans déclencheur dans l'application (invitation reçue, thème
//! reçu, connexion à un service, mise à jour prête) ne se voient qu'ici.

use std::rc::Rc;

use mixtape_core::ProviderId;
use mixtape_theme::{Color, Theme};
use mixtape_ui::components::*;
use mixtape_ui::components::{Menu, MenuItem};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{IconName, InputState, ToHsla};

use crate::atelier::Atelier;
use crate::demo::{self, OUTPUTS};
use crate::dialogs::{self, Emit, Event, PlaylistChoice};
use crate::fullscreen::{self, FullTab, FullView, PlayerEmit};

/// État des dialogues de l'atelier (ils restent manipulables).
pub struct GalleryState {
    pub name: Entity<InputState>,
    pub add_query: Entity<InputState>,
    pub palette: Entity<InputState>,
    pub picker: Entity<InputState>,
    pub color: usize,
    pub shared: bool,
    pub checked: Vec<bool>,
    pub palette_selected: usize,
    pub output: usize,
    pub normalize: bool,
    pub for_all: bool,
    pub remember: bool,
    pub premium: bool,
    pub full_tab: FullTab,
    pub position_ms: u64,
}

impl GalleryState {
    pub fn new(window: &mut Window, cx: &mut Context<Atelier>) -> Self {
        let input =
            |value: &str, placeholder: String, window: &mut Window, cx: &mut Context<Atelier>| {
                let value = value.to_owned();
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(placeholder)
                        .default_value(value)
                })
            };
        let name = input("Road trip Bretagne", t!("np-name-placeholder"), window, cx);
        let add_query = input("", t!("atp-search"), window, cx);
        let palette = input("soir", t!("palette-placeholder"), window, cx);
        let picker = input("so", t!("atp-search"), window, cx);
        for e in [&name, &add_query, &palette, &picker] {
            cx.observe(e, |_, _, cx| cx.notify()).detach();
        }
        Self {
            name,
            add_query,
            palette,
            picker,
            color: 3,
            shared: true,
            checked: vec![true, false, false],
            palette_selected: 0,
            output: 0,
            normalize: true,
            for_all: true,
            remember: true,
            premium: true,
            full_tab: FullTab::Lyrics,
            position_ms: 102_000,
        }
    }
}

/// Quel dialogue de l'atelier a émis l'évènement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    NewPlaylist,
    AddTo,
    Palette,
    Output,
    Delete,
    Replace,
    Connect,
    Other,
}

fn frame(theme: &Theme, title: &str, note: &str, body: impl IntoElement, footer: &str) -> Div {
    let c = &theme.colors;
    div()
        .flex()
        .flex_col()
        .rounded(px(14.0))
        .border_1()
        .border_color(c.text_primary.alpha(0.08))
        .bg(c.surface_raised.alpha(0.35))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .justify_between()
                .px(px(16.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(c.text_primary.alpha(0.07))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(c.text_secondary.hsla())
                        .child(note.to_owned()),
                ),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h(px(440.0))
                .p(px(8.0))
                .child(body),
        )
        .child(
            div()
                .px(px(16.0))
                .py(px(10.0))
                .border_t_1()
                .border_color(c.text_primary.alpha(0.07))
                .font_family(theme.typography.font_mono.clone())
                .text_size(px(11.0))
                .text_color(c.text_secondary.hsla())
                .child(footer.to_owned()),
        )
}

/// Liste de pistes de démo, `highlight` en surbrillance (cible du menu).
fn track_list(theme: &Theme, highlight: &[usize], checks: bool, cx: &App) -> Div {
    let c = &theme.colors;
    let colors = [0xE8C25A, 0xE77B6B, 0x8FB8A8, 0x9DB7D9, 0xC9A27E];
    div().flex().flex_col().gap(px(2.0)).children(
        demo::playlist_tracks()
            .into_iter()
            .take(5)
            .enumerate()
            .map(move |(i, t)| {
                let on = highlight.contains(&i);
                let hex = colors[i % colors.len()];
                let color = Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(46.0))
                    .px(px(8.0))
                    .rounded(px(8.0))
                    .when(on, |d| {
                        d.bg(c.accent.alpha(0.1))
                            .border_1()
                            .border_color(c.accent.alpha(0.35))
                    })
                    .when(checks, |d| d.child(checkbox(on, cx)))
                    .child(
                        Cover::new(dialogs::monogram(t.title), color)
                            .size(px(30.0))
                            .radius(px(6.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t.title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t.artist),
                            ),
                    )
            }),
    )
}

fn placed(el: impl IntoElement, left: f32, top: f32) -> Div {
    div().absolute().left(px(left)).top(px(top)).child(el)
}

fn it(id: &'static str, icon: IconName, label: String) -> MenuItem {
    MenuItem::new(id, label).icon(icon)
}

impl Atelier {
    fn emit(&self, which: Which, cx: &mut Context<Self>) -> Emit {
        let this = cx.entity().downgrade();
        Rc::new(move |ev, _, cx| {
            let _ = this.update(cx, |a, cx| {
                let g = &mut a.gallery;
                match (which, ev) {
                    (Which::NewPlaylist, Event::Pick(i)) => g.color = i,
                    (Which::NewPlaylist | Which::Other, Event::Set(b)) => g.shared = b,
                    (Which::AddTo, Event::Toggle(i)) => {
                        if let Some(c) = g.checked.get_mut(i) {
                            *c = !*c;
                        }
                    }
                    (Which::Palette, Event::Pick(i)) => g.palette_selected = i,
                    (Which::Output, Event::Pick(i)) => g.output = i,
                    (Which::Output, Event::Set(b)) => g.normalize = b,
                    (Which::Delete, Event::Set(b)) => g.for_all = b,
                    (Which::Replace, Event::Set(b)) => g.remember = b,
                    (Which::Connect, Event::Set(b)) => g.premium = b,
                    (_, Event::Copy(text)) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(text))
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
    }

    fn caption_upper(theme: &Theme, text: String) -> Div {
        div()
            .pb(px(10.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text_secondary.hsla())
            .child(text.to_uppercase())
    }

    pub(crate) fn dialogs_gallery(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let g = &self.gallery;
        let choices: Vec<PlaylistChoice> = demo::playlists()
            .into_iter()
            .filter(|p| p.kind != demo::PlaylistKind::Imported)
            .take(3)
            .map(|p| PlaylistChoice {
                monogram: p.monogram.into(),
                color: p.color,
                title: p.title.into(),
                meta: if p.kind == demo::PlaylistKind::Local {
                    t!("atp-meta-local", tracks = p.track_count)
                } else {
                    t!(
                        "atp-meta-shared",
                        tracks = p.track_count,
                        members = p.members.len().min(3)
                    )
                },
            })
            .collect();
        let rd = &demo::playlists()[0];
        let members: Vec<dialogs::ShareMember> = vec![
            (
                Peer {
                    name: t!("share-you", name = demo::me().name.to_string()).into(),
                    ..demo::me()
                },
                t!("role-owner"),
                false,
            ),
            (demo::peer("Inès"), t!("role-editor-f"), true),
            (demo::peer("Malo"), t!("role-editor"), true),
        ];
        let palette_hits: Vec<PlaylistChoice> = {
            let q = g.palette.read(cx).value().to_lowercase();
            demo::playlists()
                .into_iter()
                .filter(|p| !q.is_empty() && p.title.to_lowercase().contains(&q))
                .map(|p| PlaylistChoice {
                    monogram: p.monogram.into(),
                    color: p.color,
                    title: p.title.into(),
                    meta: String::new(),
                })
                .collect()
        };
        let track_menu = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(16.0))
            .rounded(px(16.0))
            .border_1()
            .border_dashed()
            .border_color(theme.colors.text_primary.alpha(0.12))
            .min_h(px(420.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .p(px(10.0))
                    .rounded(px(10.0))
                    .bg(theme.colors.surface_raised.alpha(0.7))
                    .child(
                        Cover::new("LV", Color::rgb(0x8F, 0xB8, 0xA8))
                            .size(px(38.0))
                            .radius(px(6.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Lumière de verre"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.colors.text_secondary.hsla())
                                    .child("Les Quais Bleus"),
                            ),
                    ),
            )
            .child(
                div().pl(px(170.0)).child(
                    Menu::new("gallery-track-menu")
                        .width(270.0)
                        .item(
                            it("g-play", IconName::Play, t!("menu-play-now"))
                                .forced(ForcedState::Hover),
                        )
                        .item(it("g-queue", IconName::PlayNext, t!("menu-add-queue")))
                        .item(it("g-add", IconName::Plus, t!("menu-add-playlist")).submenu(true))
                        .separator()
                        .item(it("g-artist", IconName::User, t!("menu-view-artist")))
                        .item(it("g-copy", IconName::Copy, t!("menu-copy-link")))
                        .separator()
                        .item(
                            it("g-remove", IconName::Trash, t!("menu-remove-playlist"))
                                .danger(true),
                        ),
                ),
            );
        let pending_update = div()
            .flex()
            .items_end()
            .justify_end()
            .p(px(16.0))
            .min_h(px(320.0))
            .rounded(px(16.0))
            .border_1()
            .border_dashed()
            .border_color(theme.colors.text_primary.alpha(0.12))
            .child(dialogs::update_ready(
                "0.4.0",
                "1:42",
                &self.emit(Which::Other, cx),
                cx,
            ));
        let invitation = dialogs::Invitation {
            from: "Inès".into(),
            playlist: "Mock 2".into(),
            monogram: "SI".into(),
            color: Color::rgb(0xE7, 0x7B, 0x6B),
            tracks: 52,
            members: 4,
            role: t!("role-editor").to_lowercase(),
        };
        let shared_theme = dialogs::SharedTheme {
            from: "Malo".into(),
            name: "Minuit".into(),
            dark: true,
            contrast: 11.2,
            image: "quai.webp".into(),
            size: "1,2 Mo".into(),
            swatches: [
                Color::rgb(0x0E, 0x16, 0x22),
                Color::rgb(0x16, 0x22, 0x36),
                Color::rgb(0xE6, 0xEE, 0xF6),
                Color::rgb(0x4E, 0xC9, 0xB9),
            ],
            gradient: (Color::rgb(0x0E, 0x1A, 0x2B), Color::rgb(0x2A, 0x7A, 0x82)),
        };
        let original = dialogs::Version {
            provider: ProviderId::Spotify,
            note: t!("replace-premium"),
            title: "Autoroute A84".into(),
            artist: "Bruine".into(),
            duration: "3:30".into(),
        };
        let candidate = dialogs::Version {
            provider: ProviderId::YtMusic,
            note: t!("replace-score", score = 94),
            duration: "3:31".into(),
            ..original.clone()
        };
        let cell = |label: String, el: AnyElement| {
            div()
                .flex()
                .flex_col()
                .child(Self::caption_upper(theme, label))
                .child(el)
                .into_any_element()
        };
        let items: Vec<AnyElement> = vec![
            cell(
                t!("np-title"),
                dialogs::new_playlist(
                    &g.name,
                    g.color,
                    g.shared,
                    &self.emit(Which::NewPlaylist, cx),
                    cx,
                )
                .into_any_element(),
            ),
            cell(
                t!("atp-title"),
                dialogs::add_to_playlist(
                    "Lumière de verre · Les Quais Bleus",
                    &g.add_query,
                    &choices,
                    &g.checked,
                    &self.emit(Which::AddTo, cx),
                    cx,
                )
                .into_any_element(),
            ),
            cell(
                t!("gallery-share"),
                dialogs::share_playlist(
                    rd.title,
                    "mixtape://join/rd-7Kq2x9",
                    &t!("share-expiry-7d"),
                    &t!("role-editor"),
                    &members,
                    &self.emit(Which::Other, cx),
                    cx,
                )
                .into_any_element(),
            ),
            cell(t!("gallery-track-menu"), track_menu.into_any_element()),
            cell(
                t!("gallery-palette"),
                dialogs::palette(
                    &g.palette,
                    &palette_hits,
                    g.palette_selected,
                    &self.emit(Which::Palette, cx),
                    cx,
                )
                .into_any_element(),
            ),
            cell(
                t!("out-title"),
                dialogs::audio_output(
                    &OUTPUTS,
                    g.output,
                    g.normalize,
                    &self.emit(Which::Output, cx),
                    cx,
                )
                .into_any_element(),
            ),
            cell(
                t!("gallery-invite"),
                dialogs::invitation(&invitation, &self.emit(Which::Other, cx), cx)
                    .into_any_element(),
            ),
            cell(
                t!("gallery-destructive"),
                dialogs::delete_playlist(rd.title, 4, g.for_all, &self.emit(Which::Delete, cx), cx)
                    .into_any_element(),
            ),
            cell(
                t!("gallery-replace"),
                dialogs::replace_track(
                    &original,
                    &candidate,
                    g.remember,
                    &self.emit(Which::Replace, cx),
                    cx,
                )
                .into_any_element(),
            ),
            cell(
                t!("gallery-theme"),
                dialogs::theme_received(&shared_theme, &self.emit(Which::Other, cx), cx)
                    .into_any_element(),
            ),
            cell(
                t!("gallery-connect"),
                dialogs::connect_spotify(g.premium, &self.emit(Which::Connect, cx), cx)
                    .into_any_element(),
            ),
            cell(t!("gallery-update"), pending_update.into_any_element()),
        ];
        crate::atelier::section(theme, "Dialogues", "nouvelle playlist, partage, palette, sortie audio, invitation, suppression, remplacement, thème reçu, connexion, mise à jour")
            .child(div().grid().grid_cols(2).gap_x(px(40.0)).gap_y(px(36.0)).children(items))
    }

    // TODO : Refactor this shit 
    pub(crate) fn menus_gallery(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let c = &theme.colors;
        let enter = t!("key-enter");
        let title_menu = Menu::new("gm-title")
            .width(250.0)
            .item(it("gm1", IconName::Play, t!("menu-play-now")).shortcut(enter.clone()))
            .item(it("gm2", IconName::PlayNext, t!("menu-play-next")).shortcut(t!("key-alt-enter")))
            .item(it("gm3", IconName::Queue, t!("menu-add-queue")).shortcut("Q"))
            .separator()
            .item(
                it("gm4", IconName::Plus, t!("menu-add-playlist"))
                    .submenu(true)
                    .forced(ForcedState::Hover),
            )
            .item(
                it("gm5", IconName::Heart, t!("menu-save-spotify"))
                    .detail(t!("menu-save-spotify-detail")),
            )
            .separator()
            .item(it("gm6", IconName::External, t!("menu-listen-on")).submenu(true))
            .item(it("gm7", IconName::User, t!("menu-view-artist")))
            .item(it("gm8", IconName::Album, t!("menu-view-album")))
            .separator()
            .item(it("gm9", IconName::Share, t!("menu-share")).submenu(true))
            .item(it("gm10", IconName::Link, t!("menu-copy-link")).shortcut(t!("key-ctrl-c")))
            .separator()
            .item(
                it("gm11", IconName::Trash, t!("menu-remove-playlist"))
                    .shortcut(t!("key-delete"))
                    .danger(true),
            );
        let picker_rows = demo::playlists()
            .into_iter()
            .filter(|p| p.kind != demo::PlaylistKind::Imported)
            .take(3)
            .enumerate()
            .map(|(i, p)| {
                div()
                    .id(("gp-row", i))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .when(i == 0, |d| d.bg(c.text_primary.alpha(0.06)))
                    .child(
                        Cover::new(p.monogram, p.color)
                            .size(px(26.0))
                            .radius(px(5.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(p.title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!(
                                        "atp-meta-shared",
                                        tracks = p.track_count,
                                        members = p.members.len()
                                    )),
                            ),
                    )
            });
        let picker = menu_surface(cx)
            .w(px(230.0))
            .gap(px(4.0))
            .child(TextField::new(&self.gallery.picker).icon(IconName::Search))
            .children(picker_rows)
            .child(
                div()
                    .my(px(3.0))
                    .mx(px(6.0))
                    .h(px(1.0))
                    .bg(c.text_primary.alpha(0.08)),
            )
            .child(MenuItem::new("gp-new", t!("menu-new-playlist")).icon(IconName::Plus))
            .child(
                div()
                    .px(px(10.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("menu-already-in", count = 2)),
            );
        let picker_menu = div()
            .flex()
            .items_start()
            .gap(px(4.0))
            .child(
                Menu::new("gm-picker-main")
                    .width(200.0)
                    .item(it("gpm1", IconName::Queue, t!("menu-add-queue")))
                    .item(
                        it("gpm2", IconName::Plus, t!("menu-add-playlist"))
                            .submenu(true)
                            .open(true),
                    )
                    .item(it("gpm3", IconName::Heart, t!("menu-save-spotify"))),
            )
            .child(picker);
        let unavailable = Menu::new("gm-unavailable")
            .width(260.0)
            .notice(t!("menu-unavailable-notice"))
            .item(
                it(
                    "gu1",
                    IconName::Play,
                    t!("menu-play-on", service = "YouTube Music"),
                )
                .shortcut(enter.clone()),
            )
            .item(it(
                "gu2",
                IconName::Play,
                t!("menu-play-on", service = "SoundCloud"),
            ))
            .item(it("gu3", IconName::PlayNext, t!("menu-add-queue")).disabled(true))
            .separator()
            .item(it("gu4", IconName::Search, t!("menu-find-equivalent")))
            .item(it("gu5", IconName::Bell, t!("menu-notify", name = "Inès")))
            .item(it("gu6", IconName::Link, t!("menu-copy-link")).shortcut(t!("key-ctrl-c")))
            .separator()
            .item(
                it("gu7", IconName::Trash, t!("menu-remove-playlist"))
                    .shortcut(t!("key-delete"))
                    .danger(true),
            );
        let multi = Menu::new("gm-multi")
            .width(230.0)
            .header(t!("menu-selected", count = 3))
            .item(it("gs1", IconName::PlayNext, t!("menu-play-next")))
            .item(it("gs2", IconName::Queue, t!("menu-add-queue")).shortcut("Q"))
            .item(it("gs3", IconName::Plus, t!("menu-add-playlist")).submenu(true))
            .separator()
            .item(it("gs4", IconName::ArrowUp, t!("menu-move-up")).shortcut(t!("key-alt-up")))
            .item(it("gs5", IconName::ArrowDown, t!("menu-move-down")).shortcut(t!("key-alt-down")))
            .separator()
            .item(
                it("gs6", IconName::Trash, t!("menu-remove-n", count = 3))
                    .shortcut(t!("key-delete"))
                    .danger(true),
            );
        let playlist_owner = Menu::new("gm-pl-owner")
            .width(196.0)
            .item(it("gpo1", IconName::Play, t!("menu-play")))
            .item(it("gpo2", IconName::Shuffle, t!("menu-shuffle")))
            .item(
                it("gpo3", IconName::Sync, t!("menu-sync"))
                    .detail(t!("menu-sync-with", names = "Inès, Malo, Jade")),
            )
            .separator()
            .item(it("gpo4", IconName::Edit, t!("menu-edit")))
            .item(it("gpo5", IconName::UserPlus, t!("menu-invite")))
            .item(it("gpo6", IconName::Link, t!("menu-copy-invite")))
            .separator()
            .item(it("gpo7", IconName::Pin, t!("menu-pin")).checked(true))
            .separator()
            .item(it("gpo8", IconName::Trash, t!("menu-delete-playlist")).danger(true));
        let playlist_guest = Menu::new("gm-pl-guest")
            .width(196.0)
            .item(it("gpg1", IconName::Play, t!("menu-play")))
            .item(it("gpg2", IconName::Shuffle, t!("menu-shuffle")))
            .item(it("gpg3", IconName::Sync, t!("menu-sync")))
            .separator()
            .item(it("gpg4", IconName::Users, t!("menu-members")))
            .item(
                it("gpg5", IconName::Link, t!("menu-copy-invite"))
                    .detail(t!("menu-owner-only"))
                    .disabled(true),
            )
            .separator()
            .item(it("gpg6", IconName::Pin, t!("menu-pin")))
            .separator()
            .item(it("gpg7", IconName::LogOut, t!("menu-leave")).danger(true));
        let ines = demo::peer("Inès");
        let friend = Menu::new("gm-friend")
            .width(236.0)
            .element(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(8.0))
                    .pt(px(4.0))
                    .pb(px(10.0))
                    .mb(px(4.0))
                    .border_b_1()
                    .border_color(c.text_primary.alpha(0.08))
                    .child(Avatar::new(ines.clone()).diameter(30.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Inès"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c.success.hsla())
                                    .child(t!("friend-online-on", service = "Spotify")),
                            ),
                    ),
            )
            .item(it("gf1", IconName::User, t!("menu-profile")))
            .item(
                it("gf2", IconName::Sync, t!("menu-listen-with", name = "Inès"))
                    .detail(t!("menu-listen-with-detail", playlist = "Mock 1")),
            )
            .item(it("gf3", IconName::Mail, t!("menu-send-playlist")))
            .item(it("gf4", IconName::Plus, t!("menu-invite-to")).submenu(true))
            .separator()
            .item(it("gf5", IconName::Mute, t!("menu-mute")))
            .separator()
            .item(it("gf6", IconName::Close, t!("menu-unfriend")).danger(true))
            .item(it("gf7", IconName::Ban, t!("menu-block")).danger(true));
        let queue = Menu::new("gm-queue")
            .width(220.0)
            .item(it("gq1", IconName::Play, t!("menu-play-now")).shortcut(enter.clone()))
            .item(it("gq2", IconName::ArrowUp, t!("menu-move-first")).shortcut(t!("key-alt-up")))
            .item(it("gq3", IconName::ArrowDown, t!("menu-move-last")).shortcut(t!("key-alt-down")))
            .separator()
            .item(it("gq4", IconName::Plus, t!("menu-add-playlist")).submenu(true))
            .separator()
            .item(
                it("gq5", IconName::Close, t!("menu-remove-queue"))
                    .shortcut(t!("key-delete"))
                    .danger(true),
            );
        let anchored_menu = Menu::new("gm-anchored")
            .width(220.0)
            .item(it("ga1", IconName::Play, t!("menu-play")))
            .item(it("ga2", IconName::PlayNext, t!("menu-play-next")))
            .item(it("ga3", IconName::Plus, t!("menu-add-playlist")).submenu(true))
            .item(it("ga4", IconName::Link, t!("menu-copy-link")))
            .item(it("ga5", IconName::Trash, t!("menu-remove-playlist")).danger(true));
        let anchored = div()
            .relative()
            .size_full()
            .min_h(px(420.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .p(px(8.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(
                        div()
                            .text_color(c.text_primary.hsla())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("gallery-anchor-title")),
                    )
                    .child(t!("gallery-anchor-1"))
                    .child(t!("gallery-anchor-2"))
                    .child(t!("gallery-anchor-3")),
            )
            .child(
                div()
                    .absolute()
                    .right(px(70.0))
                    .bottom(px(58.0))
                    .child(anchored_menu),
            )
            .child(
                div()
                    .absolute()
                    .right(px(70.0))
                    .bottom(px(16.0))
                    .size(px(30.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(c.text_primary.alpha(0.08))
                    .child(Icon::new(IconName::More).size(px(16.0))),
            );
        let state_row = |label: &str, item: MenuItem| {
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .w(px(100.0))
                        .text_size(px(11.0))
                        .text_color(c.text_secondary.hsla())
                        .child(label.to_owned()),
                )
                .child(div().w(px(230.0)).child(item))
        };
        let next = t!("menu-play-next");
        let anatomy = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(8.0))
            .child(state_row(
                "Repos",
                it("as1", IconName::PlayNext, next.clone()).shortcut(t!("key-alt-enter")),
            ))
            .child(state_row(
                "Survol",
                it("as2", IconName::PlayNext, next.clone())
                    .shortcut(t!("key-alt-enter"))
                    .forced(ForcedState::Hover),
            ))
            .child(state_row(
                "Focus clavier",
                it("as3", IconName::PlayNext, next.clone())
                    .shortcut(t!("key-alt-enter"))
                    .forced(ForcedState::Focus),
            ))
            .child(state_row(
                "Coché",
                it("as4", IconName::Pin, t!("menu-pin")).checked(true),
            ))
            .child(state_row(
                "Sous-menu",
                it("as5", IconName::Plus, t!("menu-add-to")).submenu(true),
            ))
            .child(state_row(
                "Désactivé",
                it("as6", IconName::Link, t!("menu-copy-link")).disabled(true),
            ))
            .child(state_row(
                "Danger",
                it("as7", IconName::Trash, t!("menu-delete"))
                    .shortcut(t!("key-delete"))
                    .danger(true),
            ))
            .child(state_row(
                "Danger · survol",
                it("as8", IconName::Trash, t!("menu-delete"))
                    .shortcut(t!("key-delete"))
                    .danger(true)
                    .forced(ForcedState::Hover),
            ))
            .child(state_row(
                "Libellé long",
                it(
                    "as9",
                    IconName::Plus,
                    t!(
                        "menu-add-named",
                        title = "Lumière de verre (version longue remasterisée)"
                    ),
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.0))
                    .pt(px(18.0))
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("gallery-keys")),
            );
        let list_with =
            |highlight: &[usize], checks: bool, menu: AnyElement, left: f32, top: f32| {
                div()
                    .relative()
                    .size_full()
                    .child(track_list(theme, highlight, checks, cx))
                    .child(placed(menu, left, top))
                    .into_any_element()
            };
        let members = div()
            .relative()
            .size_full()
            .child(div().flex().flex_col().gap(px(14.0)).p(px(8.0)).children(
                ["Inès", "Malo", "Jade"].into_iter().map(|n| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            Avatar::new(Peer {
                                online: None,
                                ..demo::peer(n)
                            })
                            .diameter(28.0),
                        )
                        .child(div().text_size(px(13.0)).child(n))
                }),
            ))
            .child(placed(friend, 110.0, 20.0))
            .into_any_element();
        let playlists = div()
            .flex()
            .gap(px(8.0))
            .items_start()
            .child(playlist_owner)
            .child(playlist_guest)
            .into_any_element();
        let frames: Vec<AnyElement> = vec![
            frame(
                theme,
                &t!("gallery-m-title"),
                &t!("gallery-m-title-note"),
                list_with(&[1], false, title_menu.into_any_element(), 140.0, 30.0),
                "TrackMenu · ouvert au curseur · 15 entrées max",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("menu-add-playlist"),
                &t!("gallery-m-picker-note"),
                list_with(&[1], false, picker_menu.into_any_element(), 40.0, 30.0),
                "PlaylistPicker · ouvre à droite, bascule à gauche au bord",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("gallery-m-unavailable"),
                &t!("gallery-m-unavailable-note"),
                list_with(&[1], false, unavailable.into_any_element(), 130.0, 34.0),
                "TrackMenu::unavailable · actions de repli en premier",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("gallery-m-multi"),
                &t!("gallery-m-multi-note"),
                list_with(&[0, 1, 3], true, multi.into_any_element(), 150.0, 140.0),
                "MultiMenu · pas de « Voir l’artiste » (cible ambiguë)",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("gallery-m-playlist"),
                &t!("gallery-m-playlist-note"),
                playlists,
                "PlaylistMenu · entrées filtrées par rôle, jamais masquées sans raison",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("gallery-m-friend"),
                &t!("gallery-m-friend-note"),
                members,
                "FriendMenu · en-tête d’identité, actions sociales, actions sensibles",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("nav-queue"),
                &t!("gallery-m-queue-note"),
                list_with(&[2], false, queue.into_any_element(), 170.0, 120.0),
                "QueueMenu · ajouté par Inès : mention dans le titre",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("gallery-m-anchored"),
                &t!("gallery-m-anchored-note"),
                anchored.into_any_element(),
                "anchor: Anchor::BottomRight · flip: auto · max_h: 70%",
            )
            .into_any_element(),
            frame(
                theme,
                &t!("gallery-m-anatomy"),
                &t!("gallery-m-anatomy-note"),
                anatomy.into_any_element(),
                "MenuItem · 32 px · rayon 7 px · icône 16 px · hit 100 % de la ligne",
            )
            .into_any_element(),
        ];
        let _ = cx;
        crate::atelier::section(theme, "Menus contextuels", "un seul composant, plusieurs contextes : lire, organiser, partager, puis les actions destructrices")
            .child(div().grid().grid_cols(3).gap(px(16.0)).children(frames))
    }

    pub(crate) fn full_player_preview(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let d = &demo::tracks()[0];
        let view = FullView {
            title: d.title.into(),
            artist: d.artist.into(),
            album: Some("Quais".into()),
            provider: ProviderId::YtMusic,
            fallback_from: Some(ProviderId::Spotify),
            monogram: d.monogram.into(),
            color: d.color,
            image: None,
            position_ms: self.gallery.position_ms,
            duration_ms: d.duration_ms,
            playing: true,
            liked: false,
            shuffle: false,
            repeat: false,
            lyrics_credit: None,
            lyrics: fullscreen::LyricsView::Synced(
                demo::lyrics()
                    .into_iter()
                    .map(|(t, l)| (t, l.to_owned()))
                    .collect(),
            ),
            upcoming: demo::tracks()
                .into_iter()
                .skip(1)
                .enumerate()
                .map(|(i, t)| (i, t.title.to_owned(), t.artist.to_owned(), t.duration_ms))
                .collect(),
            still: false,
            backdrop: None,
            cover_size: 400.0,
            top_inset: 0.0,
            session: demo::friends()
                .into_iter()
                .filter(|p| p.online == Some(true))
                .take(2)
                .collect(),
        };
        let this = cx.entity().downgrade();
        let emit: PlayerEmit = Rc::new(move |ev, _, cx| {
            let _ = this.update(cx, |a, cx| {
                match ev {
                    fullscreen::PlayerEvent::Tab(t) => a.gallery.full_tab = t,
                    fullscreen::PlayerEvent::SeekMs(ms) => a.gallery.position_ms = ms,
                    fullscreen::PlayerEvent::Seek(v) => {
                        a.gallery.position_ms = (v * 224_000.0) as u64
                    }
                    fullscreen::PlayerEvent::Next => {
                        a.gallery.position_ms = (a.gallery.position_ms + 9_000).min(224_000)
                    }
                    fullscreen::PlayerEvent::Previous => {
                        a.gallery.position_ms = a.gallery.position_ms.saturating_sub(9_000)
                    }
                    _ => {}
                }
                cx.notify();
            });
        });
        crate::atelier::section(theme, "Lecteur plein écran", "paroles synchronisées, file d’attente et crédits ; suivant et précédent décalent la position")
            .child(
                div()
                    .h(px(860.0))
                    .rounded(px(14.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.colors.text_primary.alpha(0.08))
                    .child(fullscreen::full_player(&view, self.gallery.full_tab, &emit, cx)),
            )
    }
}
