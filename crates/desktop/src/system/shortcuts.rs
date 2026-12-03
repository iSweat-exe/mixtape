//! Global shortcuts: they work when Mixtape is not the active window.
//!
//! Not available where the system forbids it (Wayland): [`Shortcuts::start`] then fails and the
//! interface says so.

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use super::Command;

/// The shortcuts, in the order they are listed in the settings.
fn bindings() -> [(HotKey, Command); 3] {
    let keys = Modifiers::CONTROL | Modifiers::ALT;
    [
        (HotKey::new(Some(keys), Code::Space), Command::PlayPause),
        (HotKey::new(Some(keys), Code::ArrowRight), Command::Next),
        (HotKey::new(Some(keys), Code::ArrowLeft), Command::Previous),
    ]
}

/// Registered shortcuts; they are released when this is dropped.
pub struct Shortcuts {
    manager: GlobalHotKeyManager,
    keys: Vec<(u32, Command)>,
}

impl std::fmt::Debug for Shortcuts {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Shortcuts")
            .field("keys", &self.keys.len())
            .finish_non_exhaustive()
    }
}

impl Shortcuts {
    /// Must be called from the main thread (a system requirement on macOS and Windows).
    pub fn start() -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let mut keys = Vec::new();
        for (hotkey, command) in bindings() {
            manager.register(hotkey).map_err(|e| e.to_string())?;
            keys.push((hotkey.id(), command));
        }
        Ok(Self { manager, keys })
    }

    /// Commands for the shortcuts pressed since the last call.
    pub fn poll(&self) -> Vec<Command> {
        let mut out = Vec::new();
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state != HotKeyState::Pressed {
                continue;
            }
            if let Some((_, command)) = self.keys.iter().find(|(id, _)| *id == event.id) {
                out.push(*command);
            }
        }
        out
    }
}

impl Drop for Shortcuts {
    fn drop(&mut self) {
        for (hotkey, _) in bindings() {
            let _ = self.manager.unregister(hotkey);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, bindings};

    #[test]
    fn each_shortcut_has_its_own_identity() {
        let list = bindings();
        let mut ids: Vec<u32> = list.iter().map(|(k, _)| k.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), list.len());
        assert_eq!(list[0].1, Command::PlayPause);
    }
}
