//! The profile as the person's other devices see it: each like, listen, position and setting
//! becomes an item of a [`Ledger`], and what they send becomes likes, listens… again.
//!
//! Listens and positions carry their own time: their items are made when they are asked for.
//! Likes, podcasts and settings do not: [`OwnDevices`] remembers when each changed.

use std::collections::BTreeMap;

use mixtape_core::{TrackRef, now_ms};
use mixtape_share::Track;
use mixtape_share::personal::{EPISODE, Item, Items, LISTEN, Ledger, Personal, short_hash};
use mixtape_userdata::episodes::Point;
use mixtape_userdata::history::{Listen, MAX_ENTRIES};
use mixtape_userdata::own_devices::OwnDevices;
use mixtape_userdata::podcasts::Show;
use mixtape_userdata::settings::Settings;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Desk, State};

const LIKE: &str = "like/";
/// Files of this device: remembered to keep their place, never sent.
const LOCAL_LIKE: &str = "like/local:";
const PODCAST: &str = "podcast/";
const SETTING: &str = "setting/";
/// Listens started up to this time, in seconds, were erased.
const CLEARED: &str = "history/cleared";
/// Listens kept alike: the latest ones. Fewer than a history holds, or a device filled up with
/// its own files would be offered again and again the old ones it has no room for.
const SHARED_LISTENS: usize = MAX_ENTRIES / 2;

/// The settings that make sense on every device. Accounts, keys, folders, the sound output,
/// the network and what the system does stay where they were set: a new setting is not sent
/// before it is added here.
fn is_shared(
    section: &str,
    field: &str,
) -> bool {
    match section {
        "deezer" | "notifications" | "discord" => true,
        "appearance" => {
            matches!(field, "dim" | "blur" | "accent_from_artwork" | "reduce_motion")
        }
        "audio" => field != "output",
        "system" => field == "history",
        "app" => matches!(field, "color" | "hide_no_friends"),
        _ => false,
    }
}

fn like_key(track: &TrackRef) -> String {
    format!("{LIKE}{}:{}", track.provider.as_str(), track.id)
}

fn listen_key(listen: &Listen) -> String {
    format!("{LISTEN}{}/{}", listen.at, short_hash(&format!("{}\0{}", listen.title, listen.artist)))
}

fn text(value: &impl Serialize) -> Option<String> {
    serde_json::to_string(value).ok()
}

fn read<T: DeserializeOwned>(item: &Item) -> Option<T> {
    serde_json::from_str(item.value.as_deref()?).ok()
}

/// The shared settings, by key.
fn settings_items(settings: &Settings) -> BTreeMap<String, String> {
    let Ok(Value::Object(sections)) = serde_json::to_value(settings) else {
        return BTreeMap::new();
    };
    let mut found = BTreeMap::new();
    for (section, fields) in sections {
        let Value::Object(fields) = fields else { continue };
        for (field, value) in fields {
            if is_shared(&section, &field) {
                found.insert(format!("{SETTING}{section}.{field}"), value.to_string());
            }
        }
    }
    found
}

/// These settings with one of them replaced; `None` when this version does not know it, or
/// cannot read its value.
fn with_setting(
    settings: &Settings,
    key: &str,
    value: &str,
) -> Option<Settings> {
    let (section, field) = key.strip_prefix(SETTING)?.split_once('.')?;
    if !is_shared(section, field) {
        return None;
    }
    let mut all = serde_json::to_value(settings).ok()?;
    *all.get_mut(section)?.get_mut(field)? = serde_json::from_str(value).ok()?;
    serde_json::from_value(all).ok()
}

/// The last change first.
fn by_stamp<T: DeserializeOwned>(
    ledger: &Ledger,
    prefix: &str,
) -> Vec<T> {
    let mut found: Vec<(u64, T)> =
        ledger.under(prefix).filter_map(|(_, i)| Some((i.stamp, read(i)?))).collect();
    found.sort_by_key(|(stamp, _)| std::cmp::Reverse(*stamp));
    found.into_iter().map(|(_, value)| value).collect()
}

impl State {
    /// Remembers the likes and podcasts not known yet. What is missing is never taken for a
    /// deletion: a file that cannot be read also gives an empty list.
    pub(super) fn observe(&mut self) {
        let likes = self.likes.tracks().iter().map(|t| (like_key(t), text(&Track(t.clone()))));
        let shows = self.podcasts.shows().iter().map(|s| (format!("{PODCAST}{}", s.id), text(s)));
        let new: Vec<(String, Option<String>)> = likes
            .chain(shows)
            .filter(|(key, _)| self.own.items().get(key).is_none_or(|i| i.value.is_none()))
            .collect();
        let first = self.own.is_first();
        if new.is_empty() && !first {
            return;
        }
        // Both lists start with the latest. What was there before anything was remembered gets
        // the first moments of time: any later change on another device wins.
        // What is found later is dated just before now, never now: a like made in the same
        // millisecond is still the latest.
        let (count, now) = (new.len() as u64, now_ms());
        for (i, (key, value)) in new.into_iter().enumerate() {
            let rank = count - i as u64;
            let at = if first { rank } else { now.saturating_sub(count + 1) + rank };
            self.own.items_mut().change(key, value, at);
        }
        self.write_own();
    }

    fn write_own(&mut self) {
        // Not written: what changed is remembered until the application closes, and what is
        // new will be observed again.
        let _ = self.own.save();
    }

    /// A like or a podcast changed here.
    pub(super) fn changed_like(
        &mut self,
        track: &TrackRef,
        liked: bool,
    ) {
        let value = if liked { text(&Track(track.clone())) } else { None };
        self.changed(like_key(track), value);
    }

    pub(super) fn changed_podcast(
        &mut self,
        show: &Show,
        followed: bool,
    ) {
        let value = if followed { text(show) } else { None };
        self.changed(format!("{PODCAST}{}", show.id), value);
    }

    pub(super) fn cleared_history(&mut self) {
        self.changed(CLEARED.to_owned(), Some((now_ms() / 1000).to_string()));
    }

    fn changed(
        &mut self,
        key: String,
        value: Option<String>,
    ) {
        self.own.items_mut().change(key, value, now_ms());
        self.write_own();
        self.to_send = true;
    }

    pub(super) fn changed_settings(
        &mut self,
        before: &Settings,
    ) {
        let (before, after) = (settings_items(before), settings_items(&self.settings));
        let now = now_ms();
        let mut any = false;
        for (key, value) in after {
            if before.get(&key) != Some(&value) {
                self.own.items_mut().change(key, Some(value), now);
                any = true;
            }
        }
        if any {
            self.write_own();
            self.to_send = true;
        }
    }

    fn cleared_at(&self) -> u64 {
        self.own.items().get(CLEARED).and_then(read).unwrap_or(0)
    }

    /// Everything the other devices may have.
    fn ledger(&self) -> Ledger {
        let mut all = Ledger::default();
        for (key, item) in self.own.items().items() {
            if !key.starts_with(LOCAL_LIKE) {
                all.put(key.clone(), item.clone());
            }
        }
        for (key, point) in self.episodes.points() {
            all.put(format!("{EPISODE}{key}"), Item { stamp: point.at_ms, value: text(point) });
        }
        let cleared = self.cleared_at();
        let listens = self.history.recent().filter(|l| l.at > cleared);
        let shared = listens.filter(|l| l.track_ref().provider.is_shareable());
        for listen in shared.take(SHARED_LISTENS) {
            all.put(listen_key(listen), Item { stamp: listen.at, value: text(listen) });
        }
        all
    }

    /// Takes in what another device sent. The lists are written before what is remembered of
    /// them: cut off in between, the exchange is simply made again.
    fn take_in(
        &mut self,
        items: Items,
    ) -> Result<(), String> {
        let mut ledger = self.ledger();
        let sent: Items =
            items.into_iter().filter(|(key, _)| !key.starts_with(LOCAL_LIKE)).collect();
        let changed = ledger.merge(sent);
        let has = |prefix: &str| changed.iter().any(|key| key.starts_with(prefix));
        let (likes, podcasts, cleared) = (has(LIKE), has(PODCAST), has(CLEARED));

        let mut listens = Vec::new();
        let mut points = Vec::new();
        let mut settings = self.settings.clone();
        let mut remembered = Vec::new();
        for key in &changed {
            let Some(item) = ledger.get(key) else { continue };
            if let Some(episode) = key.strip_prefix(EPISODE) {
                points.extend(read::<Point>(item).map(|p| (episode.to_owned(), p)));
            } else if key.starts_with(LISTEN) {
                listens.extend(read::<Listen>(item));
            } else {
                if let Some(value) = &item.value
                    && let Some(next) = with_setting(&settings, key, value)
                {
                    settings = next;
                }
                remembered.push((key.clone(), item.clone()));
            }
        }

        for (key, item) in remembered {
            self.own.items_mut().put(key, item);
        }
        if likes {
            let tracks = by_stamp::<Track>(self.own.items(), LIKE);
            self.likes.replace(tracks.into_iter().map(|t| t.0).collect())?;
        }
        if podcasts {
            self.podcasts.replace(by_stamp(self.own.items(), PODCAST))?;
        }
        let cleared_at = self.cleared_at();
        // Erased before this device was paired: its own listens were not what was erased.
        if cleared && cleared_at >= self.own.paired_at() {
            self.history.forget_until(cleared_at)?;
        }
        listens.retain(|l| l.at > cleared_at);
        if !listens.is_empty() {
            self.history.merge(listens)?;
        }
        if !points.is_empty() {
            self.episodes.put(points)?;
        }
        if settings != self.settings {
            settings.save()?;
            self.settings = settings;
        }
        self.own.save()?;
        self.received |= !changed.is_empty();
        Ok(())
    }
}

impl Desk {
    /// Something changed here that the other devices should know soon. Asked once.
    pub fn take_to_send(&self) -> bool {
        std::mem::take(&mut self.state().to_send)
    }

    /// Something came from another device since the last call.
    pub fn take_received(&self) -> bool {
        std::mem::take(&mut self.state().received)
    }
}

impl Personal for Desk {
    fn ledger(&self) -> Ledger {
        self.state().ledger()
    }

    fn take_in(
        &self,
        items: Items,
    ) {
        // A full disk: the same items come again with the next exchange.
        if self.state().take_in(items).is_err() {
            let mut state = self.state();
            state.reload();
            state.own = OwnDevices::load();
        }
    }
}

#[cfg(test)]
mod tests;
