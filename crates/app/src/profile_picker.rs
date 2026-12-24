//! "Who is listening today?": the screen that opens when several people share the device
//! (Netflix style), where profiles are chosen, added, renamed, deleted and imported.
//!
//! It runs before the application itself: the data of a profile is only read once one has
//! been chosen (see [`crate::launch`]).

use std::rc::Rc;

use mixtape_ui::chrome::TitleBar;
use mixtape_ui::components::{
    Avatar, Banner, Button, ButtonSize, ButtonVariant, FieldSize, Icon, Peer, TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla};
use mixtape_userdata::backup::{self, Archive};
use mixtape_userdata::cloud;
use mixtape_userdata::profiles::{Profile, Profiles, system_user_name};

/// Called with the identifier of the profile that was chosen.
pub type OnPick = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Size of a profile picture on this screen.
const PICTURE: f32 = 120.0;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    Choose,
    /// Pencils over the pictures: renaming and deleting.
    Manage,
    Add,
    Rename(String),
    Delete(String),
}

pub struct ProfilePicker {
    profiles: Profiles,
    mode: Mode,
    name: Entity<InputState>,
    /// Result of the last action: (success, message).
    message: Option<(bool, String)>,
    /// Backups of other profiles found in the cloud folders of this computer.
    found: Vec<cloud::Found>,
    on_pick: OnPick,
    _subscription: Subscription,
}

/// Name shown for a profile that was never named: the person's account name on this
/// computer, otherwise a generic one.
pub(crate) fn default_name() -> String {
    system_user_name().unwrap_or_else(|| t!("profile-default-name"))
}

/// Name shown for a profile.
fn name_of(profile: &Profile) -> String {
    profile.display_name(&default_name()).to_owned()
}

/// One backup per profile: the same file is often reachable through several cloud folders
/// (a synced folder and its virtual drive), the most recent one is kept.
fn one_per_profile(mut found: Vec<cloud::Found>) -> Vec<cloud::Found> {
    found.sort_by(|a, b| b.exported_at.cmp(&a.exported_at).then_with(|| a.path.cmp(&b.path)));
    let mut seen = std::collections::HashSet::new();
    found.retain(|f| f.sync_id.is_empty() || seen.insert(f.sync_id.clone()));
    found
}

fn peer_of(profile: &Profile) -> Peer {
    let name = name_of(profile);
    let (_, color) = mixtape_userdata::library::placeholder(&name, &profile.id);
    Peer::new(name, color).image(profile.avatar())
}

impl ProfilePicker {
    pub fn new(
        profiles: Profiles,
        on_pick: OnPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("profile-name-placeholder"))
                .clean_on_escape()
        });
        let subscription = cx.subscribe_in(&name, window, |this, _, event: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.submit_name(cx);
            }
        });
        // Looking at the cloud folders reads files: not on the drawing thread.
        let task = cx.background_executor().spawn(async {
            cloud::detect()
                .into_iter()
                .flat_map(|d| cloud::list(&d.path))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |picker, cx| {
                picker.found = one_per_profile(found);
                cx.notify();
            });
        })
        .detach();
        Self {
            profiles,
            mode: Mode::Choose,
            name,
            message: None,
            found: Vec::new(),
            on_pick,
            _subscription: subscription,
        }
    }

    fn fail(
        &mut self,
        error: impl std::fmt::Display,
    ) {
        self.message = Some((false, t!("profile-action-failed", error = error.to_string())));
    }

    fn set_name_field(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name.update(cx, |input, cx| input.set_value(value, window, cx));
    }

    fn go(
        &mut self,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.message = None;
        let value = match &mode {
            Mode::Rename(id) => self.profiles.get(id).map(name_of).unwrap_or_default(),
            _ => String::new(),
        };
        self.set_name_field(&value, window, cx);
        if matches!(mode, Mode::Add | Mode::Rename(_)) {
            self.name.update(cx, |input, cx| input.focus(window, cx));
        }
        self.mode = mode;
        cx.notify();
    }

    /// Validates the name field: creates or renames.
    fn submit_name(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let value = self.name.read(cx).value().to_string();
        let result = match &self.mode {
            Mode::Add => self.profiles.add(&value, None).map(drop),
            Mode::Rename(id) => self.profiles.rename(id, &value),
            _ => return,
        };
        match result {
            Ok(()) => {
                self.message = None;
                self.mode = Mode::Choose;
            }
            Err(e) => self.fail(e),
        }
        cx.notify();
    }

    fn delete(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        match self.profiles.remove(id) {
            Ok(()) => {
                self.message = None;
                self.mode =
                    if self.profiles.list().len() > 1 { Mode::Manage } else { Mode::Choose };
            }
            Err(e) => self.fail(e),
        }
        cx.notify();
    }

    /// Reads a backup file in the background, then adds its profile.
    fn import(
        &mut self,
        path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) {
        let task = cx.background_executor().spawn(async move { Archive::read(&path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |picker, cx| {
                match result.and_then(|archive| {
                    backup::import(&mut picker.profiles, &archive, &t!("profile-imported-name"))
                }) {
                    Ok(profile) => {
                        picker.message =
                            Some((true, t!("profile-imported", name = name_of(&profile))));
                        picker.found.retain(|f| f.sync_id != profile.sync_id);
                    }
                    Err(e) => picker.fail(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_import_file(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("profile-import-pick").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = receiver.await
                && let Some(path) = paths.pop()
            {
                let _ = this.update(cx, |picker, cx| picker.import(path, cx));
            }
        })
        .detach();
    }

    fn choose(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.profiles.set_last(id);
        let on_pick = self.on_pick.clone();
        on_pick(id, window, cx);
    }
}

/// Big round picture with the name under it.
fn tile(
    id: SharedString,
    picture: Div,
    label: String,
    cx: &App,
) -> Stateful<Div> {
    let c = &cx.theme().colors;
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .w(px(PICTURE + 28.0))
        .cursor_pointer()
        .opacity(0.9)
        .hover(|s| s.opacity(1.0))
        .child(picture)
        .child(
            div()
                .w_full()
                .truncate()
                .text_center()
                .text_size(px(15.0))
                .text_color(c.text_primary.hsla())
                .child(label),
        )
}

impl Render for ProfilePicker {
    fn render(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = theme.colors.clone();
        let managing = self.mode == Mode::Manage;

        let title = match &self.mode {
            Mode::Add => t!("profile-add-title"),
            Mode::Rename(_) => t!("profile-rename-title"),
            Mode::Delete(_) => t!("profile-delete-title"),
            Mode::Manage => t!("profile-manage-title"),
            Mode::Choose => t!("profile-picker-title"),
        };

        let body: AnyElement = match self.mode.clone() {
            Mode::Add | Mode::Rename(_) => self.name_form(cx).into_any_element(),
            Mode::Delete(id) => self.delete_form(&id, cx).into_any_element(),
            Mode::Choose | Mode::Manage => self.grid(managing, cx).into_any_element(),
        };

        let notice = self.message.clone().map(|(ok, text)| {
            div()
                .max_w(px(520.0))
                .child(Banner::new(if ok { Tone::Success } else { Tone::Danger }, text))
        });

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c.surface.hsla())
            .text_color(c.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .child(TitleBar::new())
            .child(
                div().id("profile-picker").flex_1().min_h_0().overflow_y_scroll().child(
                    div()
                        .min_h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(32.0))
                        .px(px(32.0))
                        .py(px(32.0))
                        .child(
                            div()
                                .text_size(px(34.0))
                                .font_weight(FontWeight::BOLD)
                                .text_center()
                                .child(title),
                        )
                        .children(notice)
                        .child(body),
                ),
            )
    }
}

impl ProfilePicker {
    /// The profiles, then "Add a profile", then import and the footer buttons.
    fn grid(
        &self,
        managing: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = cx.theme().colors.clone();
        let deletable = self.profiles.list().len() > 1;
        let tiles: Vec<AnyElement> = self
            .profiles
            .list()
            .iter()
            .map(|profile| {
                let id = profile.id.clone();
                let delete_id = profile.id.clone();
                let picture = div()
                    .relative()
                    .child(Avatar::new(peer_of(profile)).diameter(PICTURE))
                    .when(managing, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size(px(PICTURE))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(c.surface.alpha(0.55))
                                .child(Icon::new(IconName::Edit).size(px(32.0))),
                        )
                    });
                let tile = tile(
                    SharedString::from(format!("profile-{id}")),
                    picture,
                    name_of(profile),
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if managing {
                        this.go(Mode::Rename(id.clone()), window, cx);
                    } else {
                        this.choose(&id, window, cx);
                    }
                }));
                // Deleting is a button of its own under the picture, not hidden in the rename
                // form. A sibling of the tile, so a click on it never also renames.
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(tile)
                    .when(managing && deletable, |d| {
                        d.child(
                            Button::new(SharedString::from(format!("profile-remove-{delete_id}")))
                                .label(t!("profile-delete"))
                                .icon(IconName::Trash)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Danger)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.go(Mode::Delete(delete_id.clone()), window, cx);
                                })),
                        )
                    })
                    .into_any_element()
            })
            .collect();

        let add_picture = div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(PICTURE))
            .rounded_full()
            .border_2()
            .border_dashed()
            .border_color(c.text_primary.alpha(0.3))
            .text_color(c.text_secondary.hsla())
            .child(Icon::new(IconName::Plus).size(px(40.0)));
        let add = tile("profile-add".into(), add_picture, t!("profile-add"), cx)
            .on_click(cx.listener(|this, _, window, cx| this.go(Mode::Add, window, cx)));

        // Only the profiles that are not on this device yet: a backup of a profile that is
        // already here (or was just restored) is not offered again.
        let local: std::collections::HashSet<&str> =
            self.profiles.list().iter().map(|p| p.sync_id.as_str()).collect();
        let cloud_backups: Vec<Button> = self
            .found
            .iter()
            .filter(|f| f.sync_id.is_empty() || !local.contains(f.sync_id.as_str()))
            .take(4)
            .enumerate()
            .map(|(i, f)| {
                let path = f.path.clone();
                let name =
                    if f.name.is_empty() { t!("profile-imported-name") } else { f.name.clone() };
                Button::new(SharedString::from(format!("restore-{i}")))
                    .label(t!("profile-restore-from-cloud", name = name))
                    .icon(IconName::Import)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(move |this, _, _, cx| this.import(path.clone(), cx)))
            })
            .collect();

        let footer = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(10.0))
            .child(
                Button::new("profile-manage")
                    .label(if managing { t!("profile-done") } else { t!("profile-manage") })
                    .size(ButtonSize::Small)
                    .variant(if managing {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mode = if managing { Mode::Choose } else { Mode::Manage };
                        this.go(mode, window, cx);
                    })),
            )
            .child(
                Button::new("profile-import")
                    .label(t!("profile-import"))
                    .icon(IconName::Import)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|this, _, _, cx| this.pick_import_file(cx))),
            )
            .children(cloud_backups);

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(36.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(24.0))
                    .max_w(px(900.0))
                    .children(tiles)
                    .child(add),
            )
            .child(footer)
    }

    /// Name of a new or renamed profile.
    fn name_form(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let renaming = matches!(self.mode, Mode::Rename(_));
        let delete = match &self.mode {
            Mode::Rename(id) if self.profiles.list().len() > 1 => Some(id.clone()),
            _ => None,
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(20.0))
            .w(px(380.0))
            .max_w_full()
            .child(div().w_full().child(TextField::new(&self.name).size(FieldSize::Large)))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(
                        Button::new("profile-cancel")
                            .label(t!("profile-cancel"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let mode = if matches!(this.mode, Mode::Rename(_)) {
                                    Mode::Manage
                                } else {
                                    Mode::Choose
                                };
                                this.go(mode, window, cx);
                            })),
                    )
                    .child(
                        Button::new("profile-save")
                            .label(if renaming { t!("profile-save") } else { t!("profile-create") })
                            .on_click(cx.listener(|this, _, _, cx| this.submit_name(cx))),
                    ),
            )
            .children(delete.map(|id| {
                Button::new("profile-delete")
                    .label(t!("profile-delete"))
                    .icon(IconName::Trash)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Danger)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.go(Mode::Delete(id.clone()), window, cx);
                    }))
            }))
    }

    /// "Delete this profile?": what goes away, and a way back.
    fn delete_form(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = cx.theme().colors.clone();
        let name = self.profiles.get(id).map(name_of).unwrap_or_default();
        let id = id.to_owned();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(20.0))
            .max_w(px(460.0))
            .child(
                div()
                    .text_center()
                    .text_color(c.text_secondary.hsla())
                    .child(t!("profile-delete-body", name = name)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(
                        Button::new("profile-keep")
                            .label(t!("profile-cancel"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.go(Mode::Manage, window, cx);
                            })),
                    )
                    .child(
                        Button::new("profile-confirm-delete")
                            .label(t!("profile-delete"))
                            .variant(ButtonVariant::Danger)
                            .on_click(cx.listener(move |this, _, _, cx| this.delete(&id, cx))),
                    ),
            )
    }
}
