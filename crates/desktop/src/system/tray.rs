//! Notification-area icon with a quick menu.
//!
//! Windows and macOS go through `tray-icon`, whose events are read with `poll`; Linux goes
//! through the StatusNotifierItem D-Bus protocol (`ksni`), which calls back from its own
//! thread. Either way the user's choices end up as [`Command`]s.

use super::Command;

/// Text of the menu, translated by the interface.
#[derive(Debug, Clone)]
pub struct Labels {
    pub show: String,
    pub play_pause: String,
    pub next: String,
    pub previous: String,
    pub quit: String,
}

/// RGBA pixels of a PNG.
fn decode_icon(png: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?
        .into_rgba8();
    let (w, h) = img.dimensions();
    Ok((img.into_raw(), w, h))
}

#[cfg(any(windows, target_os = "macos"))]
mod imp {
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    use super::{Command, Labels, decode_icon};

    pub struct Tray {
        _icon: TrayIcon,
        items: Vec<(MenuId, Command)>,
    }

    impl std::fmt::Debug for Tray {
        fn fmt(
            &self,
            f: &mut std::fmt::Formatter<'_>,
        ) -> std::fmt::Result {
            f.debug_struct("Tray").finish_non_exhaustive()
        }
    }

    impl Tray {
        /// Must be called from the main thread.
        pub fn start(
            labels: &Labels,
            png: &[u8],
            _commands: std::sync::mpsc::Sender<Command>,
        ) -> Result<Self, String> {
            let (rgba, w, h) = decode_icon(png)?;
            let icon = Icon::from_rgba(rgba, w, h).map_err(|e| e.to_string())?;
            let menu = Menu::new();
            let mut items = Vec::new();
            let entries = [
                (&labels.show, Command::Show),
                (&labels.play_pause, Command::PlayPause),
                (&labels.next, Command::Next),
                (&labels.previous, Command::Previous),
            ];
            for (label, command) in entries {
                let item = MenuItem::new(label, true, None);
                menu.append(&item).map_err(|e| e.to_string())?;
                items.push((item.id().clone(), command));
            }
            menu.append(&PredefinedMenuItem::separator()).map_err(|e| e.to_string())?;
            let quit = MenuItem::new(&labels.quit, true, None);
            menu.append(&quit).map_err(|e| e.to_string())?;
            items.push((quit.id().clone(), Command::Quit));
            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("Mixtape")
                .with_icon(icon)
                .build()
                .map_err(|e| e.to_string())?;
            Ok(Self { _icon: tray, items })
        }

        pub fn poll(&self) -> Vec<Command> {
            let mut out = Vec::new();
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if let Some((_, command)) = self.items.iter().find(|(id, _)| *id == event.id) {
                    out.push(*command);
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    out.push(Command::Show);
                }
            }
            out
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::StandardItem;
    use ksni::{Icon, MenuItem, Tray as KsniTray};

    use super::{Command, Labels, decode_icon};

    struct Item {
        commands: std::sync::mpsc::Sender<Command>,
        labels: Labels,
        icon: Icon,
    }

    impl Item {
        fn entry(
            &self,
            label: &str,
            command: Command,
        ) -> MenuItem<Self> {
            StandardItem {
                label: label.to_owned(),
                activate: Box::new(move |tray: &mut Self| {
                    let _ = tray.commands.send(command);
                }),
                ..Default::default()
            }
            .into()
        }
    }

    impl KsniTray for Item {
        fn id(&self) -> String {
            "mixtape".into()
        }

        fn title(&self) -> String {
            "Mixtape".into()
        }

        fn icon_pixmap(&self) -> Vec<Icon> {
            vec![self.icon.clone()]
        }

        fn activate(
            &mut self,
            _x: i32,
            _y: i32,
        ) {
            let _ = self.commands.send(Command::Show);
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            vec![
                self.entry(&self.labels.show, Command::Show),
                self.entry(&self.labels.play_pause, Command::PlayPause),
                self.entry(&self.labels.next, Command::Next),
                self.entry(&self.labels.previous, Command::Previous),
                MenuItem::Separator,
                self.entry(&self.labels.quit, Command::Quit),
            ]
        }
    }

    pub struct Tray {
        handle: Handle<Item>,
    }

    impl std::fmt::Debug for Tray {
        fn fmt(
            &self,
            f: &mut std::fmt::Formatter<'_>,
        ) -> std::fmt::Result {
            f.debug_struct("Tray").finish_non_exhaustive()
        }
    }

    /// StatusNotifierItem wants ARGB, most significant byte first.
    fn argb(rgba: &[u8]) -> Vec<u8> {
        rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect()
    }

    impl Tray {
        pub fn start(
            labels: &Labels,
            png: &[u8],
            commands: std::sync::mpsc::Sender<Command>,
        ) -> Result<Self, String> {
            let (rgba, w, h) = decode_icon(png)?;
            let icon = Icon {
                width: i32::try_from(w).map_err(|e| e.to_string())?,
                height: i32::try_from(h).map_err(|e| e.to_string())?,
                data: argb(&rgba),
            };
            let item = Item { commands, labels: labels.clone(), icon };
            let handle = item.spawn().map_err(|e| e.to_string())?;
            Ok(Self { handle })
        }

        /// Events arrive through the command queue: nothing to read here.
        pub fn poll(&self) -> Vec<Command> {
            Vec::new()
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            self.handle.shutdown().wait();
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn pixels_are_reordered_for_the_status_notifier() {
            assert_eq!(super::argb(&[1, 2, 3, 4, 5, 6, 7, 8]), [4, 1, 2, 3, 8, 5, 6, 7]);
        }
    }
}

pub use imp::Tray;
