//! Playlist management: the creation dialog, the edit page and the received
//! invitation dialog. On the edit page, only the owner changes details and rights.

use std::path::PathBuf;

use mixtape_p2p::{Invite, PlaylistId, PlaylistSettings, PublicKey, Role, Visibility};
use mixtape_ui::components::{
    Avatar, Banner, Button, ButtonSize, ButtonVariant, Cover, DialogFrame, Icon, Switch, TextField,
    Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla};

use crate::dialogs::{self, Emit, Event};
use crate::shell::overlay::Modal;
use crate::shell::widgets::{card, heading, note, peer_for, person, role_name};
use crate::shell::{AppShell, Screen};

mod edit_page;

const NAME_MAX: usize = 60;
const DESC_MAX: usize = 200;
/// Side length of the cover image stored in the document.
const COVER_SIZE: u32 = 256;

/// Draft of the creation dialog.
pub struct Draft {
    pub visibility: Visibility,
    pub invited: Vec<PublicKey>,
    pub cover: Option<Vec<u8>>,
    pub description: Entity<InputState>,
    pub friend_query: Entity<InputState>,
}

/// Draft of the edit page.
pub struct EditDraft {
    pub id: Option<PlaylistId>,
    pub settings: PlaylistSettings,
    pub confirm: Entity<InputState>,
    pub transfer_to: Option<PublicKey>,
    pub picking_owner: bool,
    pub message: Option<(bool, String)>,
    _subscriptions: Vec<Subscription>,
}

impl Draft {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        Self {
            visibility: Visibility::Private,
            invited: Vec::new(),
            cover: None,
            description: cx
                .new(|cx| InputState::new(window, cx).placeholder(t!("np-desc-placeholder"))),
            friend_query: cx
                .new(|cx| InputState::new(window, cx).placeholder(t!("np-friends-placeholder"))),
        }
    }
}

impl EditDraft {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let confirm =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("pe-confirm-placeholder")));
        let sub = cx.subscribe_in(&confirm, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            id: None,
            settings: PlaylistSettings::default(),
            confirm,
            transfer_to: None,
            picking_owner: false,
            message: None,
            _subscriptions: vec![sub],
        }
    }
}

/// Directory of cover images (local copies of the document).
fn cover_dir() -> Option<PathBuf> {
    mixtape_core::layout::covers_dir()
}

/// Local file of a cover image: written once, named after its hash.
pub fn cover_path(bytes: &[u8]) -> Option<PathBuf> {
    let dir = cover_dir()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let path = dir.join(format!("{h:016x}.jpg"));
    if !path.exists() {
        std::fs::create_dir_all(&dir).ok()?;
        mixtape_core::atomic_write(&path, bytes).ok()?;
    }
    Some(path)
}

/// Loads an image, crops it to a square and shrinks it so it stays small inside the document.
fn load_cover(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    encode_cover(&square(&img, COVER_SIZE))
}

fn square(
    img: &image::DynamicImage,
    side: u32,
) -> image::RgbImage {
    let s = img.width().min(img.height());
    let (x, y) = ((img.width() - s) / 2, (img.height() - s) / 2);
    img.crop_imm(x, y, s, s)
        .resize_exact(side, side, image::imageops::FilterType::Lanczos3)
        .to_rgb8()
}

fn encode_cover(img: &image::RgbImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
        .encode_image(img)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Cover of an imported playlist: a 2×2 mosaic of its first four distinct covers (a single one if fewer than four), like Spotify.
fn mosaic(images: &[image::DynamicImage]) -> Option<Vec<u8>> {
    match images {
        [] => None,
        [_, _, _, _, ..] => {
            let half = COVER_SIZE / 2;
            let mut out = image::RgbImage::new(COVER_SIZE, COVER_SIZE);
            for (i, img) in images.iter().take(4).enumerate() {
                let (x, y) = ((i as u32 % 2) * half, (i as u32 / 2) * half);
                image::imageops::replace(&mut out, &square(img, half), x.into(), y.into());
            }
            encode_cover(&out).ok()
        }
        [first, ..] => encode_cover(&square(first, COVER_SIZE)).ok(),
    }
}

impl AppShell {
    /// Downloads the first covers of an imported playlist in the background and uses them as its cover.
    pub(in crate::shell) fn set_mosaic_cover(
        &mut self,
        id: PlaylistId,
        urls: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let mut distinct: Vec<String> = Vec::new();
        for u in urls {
            if !distinct.contains(&u) {
                distinct.push(u);
            }
            if distinct.len() == 4 {
                break;
            }
        }
        if distinct.is_empty() {
            return;
        }
        let task = cx.background_executor().spawn(async move {
            let images: Vec<image::DynamicImage> = distinct
                .iter()
                .filter_map(|u| crate::artwork::fetch_bytes(u).ok())
                .filter_map(|b| image::load_from_memory(&b).ok())
                .collect();
            mosaic(&images)
        });
        cx.spawn(async move |this, cx| {
            let Some(bytes) = task.await else { return };
            let _ = this.update(cx, |shell, cx| {
                let Some(service) = shell.sharing.service_handle() else {
                    return;
                };
                let node = service.node();
                let Some(mut settings) = shell
                    .sharing
                    .playlists()
                    .iter()
                    .find(|p| p.id == id)
                    .map(|v| v.settings.clone())
                else {
                    return;
                };
                if settings.cover.is_none() {
                    settings.cover = Some(bytes);
                    let _ = node.set_settings(&id, &settings);
                    shell.refresh_sharing();
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

fn visibility_note(v: Visibility) -> String {
    match v {
        Visibility::Private => t!("vis-private-note"),
        Visibility::Friends => t!("vis-friends-note"),
        Visibility::Link => t!("vis-link-note"),
    }
}

fn counter(
    len: usize,
    max: usize,
    cx: &App,
) -> Div {
    let c = &cx.theme().colors;
    div()
        .text_size(px(12.0))
        .text_color(if len > max { c.danger.hsla() } else { c.text_secondary.hsla() })
        .child(format!("{len} / {max}"))
}

fn label_row(
    text: String,
    right: Option<Div>,
    cx: &App,
) -> Div {
    div()
        .flex()
        .justify_between()
        .items_center()
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().colors.text_secondary.hsla())
                .child(text),
        )
        .children(right)
}

/// Segmented picker: Private · Friends · Link.
fn visibility_picker(
    v: Visibility,
    on_pick: impl Fn(Visibility, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> Div {
    let c = cx.theme().colors.clone();
    let seg = |i: usize, label: String, value: Visibility| {
        let on = v == value;
        let pick = on_pick.clone();
        div()
            .id(("vis", i))
            .flex_1()
            .h(px(34.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .text_size(px(13.0))
            .cursor_pointer()
            .when(on, |d| {
                d.bg(c.surface_raised.hsla()).font_weight(FontWeight::SEMIBOLD).shadow_sm()
            })
            .when(!on, |d| d.text_color(c.text_secondary.hsla()))
            .on_click(move |_, window, cx| pick(value, window, cx))
            .child(label)
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .p(px(3.0))
                .rounded(px(9.0))
                .bg(c.text_primary.alpha(0.06))
                .child(seg(0, t!("vis-private"), Visibility::Private))
                .child(seg(1, t!("vis-friends"), Visibility::Friends))
                .child(seg(2, t!("vis-link"), Visibility::Link)),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(visibility_note(v)),
        )
}

impl AppShell {
    /// Resets the draft when the dialog opens.
    pub(in crate::shell) fn reset_draft(
        &mut self,
        shared: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.draft.visibility = if shared { Visibility::Friends } else { Visibility::Private };
        self.draft.invited.clear();
        self.draft.cover = None;
        self.draft.description.update(cx, |i, cx| i.set_value("", window, cx));
        self.draft.friend_query.update(cx, |i, cx| i.set_value("", window, cx));
    }

    fn pick_cover(
        &mut self,
        for_edit: bool,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("np-cover-import").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let result = load_cover(&path);
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(bytes) if for_edit => shell.edit.settings.cover = Some(bytes),
                    Ok(bytes) => shell.draft.cover = Some(bytes),
                    Err(e) => shell.edit.message = Some((false, t!("np-cover-failed", error = e))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Creates the dialog's playlist: settings, description, invitations.
    pub(in crate::shell) fn create_from_draft(
        &mut self,
        name: String,
        color: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.sharing.service_handle() else {
            self.sharing_not_ready(cx);
            return;
        };
        let node = service.node();
        let description = self.draft.description.read(cx).value().trim().to_owned();
        let name: String = name.chars().take(NAME_MAX).collect();
        let id = match node.create_playlist(&name) {
            Ok(id) => id,
            Err(e) => {
                self.social.message = Some((false, e.to_string()));
                cx.notify();
                return;
            }
        };
        if !description.is_empty() {
            let d: String = description.chars().take(DESC_MAX).collect();
            let _ = node.set_description(&id, &d);
        }
        let rgb = dialogs::SWATCHES[color % dialogs::SWATCHES.len()].to_rgb_u32();
        let settings = PlaylistSettings {
            visibility: self.draft.visibility,
            color: Some(rgb),
            cover: self.draft.cover.clone(),
            ..PlaylistSettings::default()
        };
        let _ = node.set_settings(&id, &settings);
        let mut offline = 0;
        for user in self.draft.invited.clone() {
            if node.offer(&id, user, Role::Editor).is_err() {
                offline += 1;
            }
        }
        if offline > 0 {
            self.sharing_message_set(false, t!("np-invite-offline", count = offline));
        }
        self.refresh_sharing();
        self.navigate(Screen::Shared(id), cx);
    }

    pub(in crate::shell) fn new_playlist_dialog(
        &self,
        color: usize,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let c = cx.theme().colors.clone();
        let name = self.inputs.new_playlist.read(cx).value().to_string();
        let desc = self.draft.description.read(cx).value().to_string();
        let swatch = dialogs::SWATCHES[color % dialogs::SWATCHES.len()];
        let cover_img = self.draft.cover.as_deref().and_then(cover_path);
        let q = self.draft.friend_query.read(cx).value().to_lowercase();
        let friends = self.social.friends.clone();
        let suggestions: Vec<_> = friends
            .iter()
            .filter(|f| !self.draft.invited.contains(&f.user))
            .filter(|f| {
                !q.is_empty() && person(f.pseudo.as_deref(), &f.user).to_lowercase().contains(&q)
            })
            .take(4)
            .cloned()
            .collect();
        let entity = cx.entity().downgrade();
        let pick_vis = {
            let entity = entity.clone();
            move |v: Visibility, _: &mut Window, cx: &mut App| {
                let _ = entity.update(cx, |s, cx| {
                    s.draft.visibility = v;
                    cx.notify();
                });
            }
        };
        let empty = name.trim().is_empty();
        DialogFrame::new("dlg-new-playlist")
            .title(t!("np-title"))
            .width(560.0)
            .on_close(t!("dialog-close"), on(Event::Close))
            .child(
                div()
                    .flex()
                    .gap(px(16.0))
                    .child(
                        Cover::new(dialogs::monogram(&name), swatch)
                            .size(px(96.0))
                            .radius(px(12.0))
                            .image(cover_img),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .flex_1()
                            .child(label_row(t!("np-cover-color"), None, cx))
                            .child(div().flex().flex_wrap().gap(px(8.0)).children(
                                dialogs::SWATCHES.iter().enumerate().map(|(i, sw)| {
                                    let on_it = i == color && self.draft.cover.is_none();
                                    div()
                                        .id(("np-swatch", i))
                                        .size(px(26.0))
                                        .rounded_full()
                                        .bg(sw.hsla())
                                        .cursor_pointer()
                                        .when(on_it, |d| {
                                            d.border_2().border_color(c.text_primary.hsla())
                                        })
                                        .on_click(on(Event::Pick(i)))
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("np-cover")
                                            .label(t!("np-cover-import"))
                                            .icon(IconName::Image)
                                            .size(ButtonSize::Small)
                                            .variant(ButtonVariant::Secondary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.pick_cover(false, cx)
                                            })),
                                    )
                                    .when(self.draft.cover.is_some(), |d| {
                                        d.child(
                                            Button::new("np-cover-remove")
                                                .label(t!("np-cover-remove"))
                                                .size(ButtonSize::Small)
                                                .variant(ButtonVariant::Ghost)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.draft.cover = None;
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            ),
                    ),
            )
            .child(label_row(t!("np-name"), Some(counter(name.chars().count(), NAME_MAX, cx)), cx))
            .child(TextField::new(&self.inputs.new_playlist))
            .child(label_row(t!("np-desc"), Some(counter(desc.chars().count(), DESC_MAX, cx)), cx))
            .child(TextField::new(&self.draft.description))
            .child(label_row(t!("np-visibility"), None, cx))
            .child(visibility_picker(self.draft.visibility, pick_vis, cx))
            .child(label_row(t!("np-invite-friends"), None, cx))
            .child(div().flex().flex_wrap().gap(px(6.0)).children(
                self.draft.invited.iter().enumerate().filter_map(|(i, u)| {
                    let f = friends.iter().find(|f| &f.user == u)?;
                    let name = person(f.pseudo.as_deref(), &f.user);
                    let user = *u;
                    Some(
                        div()
                            .id(("np-chip", i))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(30.0))
                            .pl(px(4.0))
                            .pr(px(10.0))
                            .rounded(px(15.0))
                            .bg(c.text_primary.alpha(0.06))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft.invited.retain(|x| *x != user);
                                cx.notify();
                            }))
                            .child(Avatar::new(peer_for(&name, &f.user, None)).diameter(22.0))
                            .child(div().text_size(px(12.0)).child(name))
                            .child(Icon::new(IconName::Close).size(px(10.0))),
                    )
                }),
            ))
            .child(TextField::new(&self.draft.friend_query).icon(IconName::Search))
            .child(div().flex().flex_col().gap(px(2.0)).children(
                suggestions.iter().enumerate().map(|(i, f)| {
                    let name = person(f.pseudo.as_deref(), &f.user);
                    let user = f.user;
                    div()
                        .id(("np-suggest", i))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .p(px(6.0))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(white().opacity(0.05)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.draft.invited.push(user);
                            this.draft.friend_query.update(cx, |i, cx| i.set_value("", window, cx));
                            cx.notify();
                        }))
                        .child(
                            Avatar::new(peer_for(&name, &f.user, Some(f.online()))).diameter(26.0),
                        )
                        .child(div().text_size(px(13.0)).child(name))
                }),
            ))
            .child(note(t!("np-note"), cx))
            .when(empty, |d| {
                d.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("np-name-required")),
                )
            })
            .footer(
                Button::new("np-cancel")
                    .label(t!("dialog-cancel"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(on(Event::Close)),
            )
            .footer(
                Button::new("np-create")
                    .label(t!("np-create"))
                    .disabled(
                        empty || name.chars().count() > NAME_MAX || desc.chars().count() > DESC_MAX,
                    )
                    .on_click(on(Event::Confirm)),
            )
            .into_any_element()
    }

    pub(in crate::shell) fn open_playlist_edit(
        &mut self,
        id: PlaylistId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.sharing.playlists().iter().find(|p| p.id == id).cloned() else {
            return;
        };
        self.edit.id = Some(id);
        self.edit.settings = view.settings.clone();
        self.edit.transfer_to = None;
        self.edit.picking_owner = false;
        self.edit.message = None;
        self.edit.confirm.update(cx, |i, cx| i.set_value("", window, cx));
        let (title, description) = self.sharing.edit_inputs();
        title.update(cx, |i, cx| i.set_value(view.title.clone(), window, cx));
        description.update(cx, |i, cx| i.set_value(view.description.clone(), window, cx));
        self.navigate(Screen::PlaylistEdit(id), cx);
    }

    fn save_playlist_edit(
        &mut self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.sharing.service_handle() else {
            return;
        };
        let node = service.node();
        let Some(view) = self.sharing.playlists().iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let (title, description) = self.sharing.edit_inputs();
        let title = title.read(cx).value().trim().chars().take(NAME_MAX).collect::<String>();
        let description =
            description.read(cx).value().trim().chars().take(DESC_MAX).collect::<String>();
        let mut result = Ok(());
        if !title.is_empty() && title != view.title {
            result = result.and(node.set_title(&id, &title));
        }
        if description != view.description {
            result = result.and(node.set_description(&id, &description));
        }
        if self.edit.settings != view.settings {
            result = result.and(node.set_settings(&id, &self.edit.settings));
        }
        self.edit.message = Some(match result {
            Ok(()) => (true, t!("pe-saved")),
            Err(e) => (false, e.to_string()),
        });
        self.refresh_sharing();
        cx.notify();
    }

    fn copy_invite_id(
        &mut self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) {
        if let Some(i) = self.lib.playlists.iter().position(|p| p.id == id) {
            self.copy_invite(i, cx);
            self.edit.message = Some((true, t!("share-copied")));
            cx.notify();
        }
    }

    pub(in crate::shell) fn on_offer(
        &mut self,
        invite: Invite,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let name = invite
            .inviter
            .clone()
            .unwrap_or_else(|| invite.playlist.owner.fmt_short().to_string());
        self.notify(
            Some((name.clone(), invite.playlist.owner)),
            t!("invite-title", name = name, playlist = invite.title.clone()),
            t!("notif-offer-body"),
        );
        if self.layer.modal.is_none()
            && let Some(window) = window
        {
            self.open_modal(Modal::Offer { playlist: invite.playlist }, window, cx);
        }
        cx.notify();
    }

    pub(in crate::shell) fn offer_dialog(
        &self,
        playlist: PlaylistId,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let offers = self.sharing.service_handle()?.node().offers();
        let inv = offers.into_iter().find(|o| o.playlist == playlist)?;
        let (monogram, color) = crate::library::placeholder(&inv.title, &inv.playlist.to_string());
        let view = dialogs::Invitation {
            from: inv
                .inviter
                .clone()
                .unwrap_or_else(|| inv.playlist.owner.fmt_short().to_string()),
            playlist: inv.title.clone(),
            monogram,
            color,
            tracks: inv.track_count,
            members: 1,
            role: role_name(inv.capability.capability.role),
        };
        Some(dialogs::invitation(&view, emit, cx).into_any_element())
    }

    pub(in crate::shell) fn offer_event(
        &mut self,
        playlist: PlaylistId,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.sharing.service_handle() else {
            return;
        };
        match ev {
            Event::Confirm => {
                if let Some(inv) =
                    service.node().offers().into_iter().find(|o| o.playlist == playlist)
                {
                    self.close_overlays(window, cx);
                    self.join_shared(inv.to_link(), window, cx);
                }
            }
            Event::Close | Event::Secondary => {
                service.node().decline_offer(&playlist);
                self.close_overlays(window, cx);
            }
            _ => {}
        }
    }

    /// The "Edit" button on the playlist page.
    pub(in crate::shell) fn edit_button(
        &self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new("pl-edit-page")
            .label(t!("menu-edit"))
            .icon(IconName::Edit)
            .variant(ButtonVariant::Secondary)
            .on_click(
                cx.listener(move |this, _, window, cx| this.open_playlist_edit(id, window, cx)),
            )
    }
}
