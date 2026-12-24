//! What deserves a system notification in the shared playlists: a friend joining, tracks
//! added (grouped over five minutes) and a lost connection.
//!
//! Pure: the caller passes what the playlists hold and the time, and words what comes back.

use std::collections::{BTreeMap, HashMap, HashSet};

use mixtape_userdata::settings::NotificationSettings;
use serde::Serialize;

/// Additions of one friend to one playlist wait this long, to be told together.
const ADDS_WINDOW_MS: u64 = 5 * 60_000;
/// One notification per friend and per minute.
const PER_FRIEND_MS: u64 = 60_000;
/// A shorter cut is not worth telling.
const OFFLINE_AFTER_MS: u64 = 60_000;
/// Older entries are history arriving late, not news.
const NEWS_MS: u64 = 3_600_000;
const DAY_MS: u64 = 24 * 3_600_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Joined,
    /// Titles of the added tracks.
    Added(Vec<String>),
}

/// One line of a playlist's activity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub author: String,
    pub name: String,
    pub mine: bool,
    pub at_ms: u64,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    pub playlist_id: String,
    pub title: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connection {
    /// Another device shares one of the playlists.
    pub has_peers: bool,
    pub connected: bool,
    /// `false` when the user chose to work offline.
    pub online: bool,
    pub unsent: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Notice {
    Joined {
        name: String,
        playlist: String,
    },
    Added {
        name: String,
        playlist: String,
        /// The first two titles.
        titles: Vec<String>,
        count: usize,
    },
    Offline {
        unsent: u32,
    },
}

#[derive(Debug)]
struct Pending {
    since: u64,
    name: String,
    titles: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Watcher {
    /// Entries already seen, by playlist.
    seen: HashMap<String, HashSet<String>>,
    /// Friends whose arrival was told, with the day.
    joined: HashSet<(String, u64)>,
    /// By playlist and author.
    pending: BTreeMap<(String, String), Pending>,
    /// Playlist titles, for additions told later.
    titles: HashMap<String, String>,
    last_sent: HashMap<String, u64>,
    offline_since: Option<u64>,
    offline_told: bool,
}

impl Watcher {
    /// Reads the activity after a change. What is there the first time is not news.
    pub fn observe(
        &mut self,
        feeds: &[Feed],
        prefs: &NotificationSettings,
        now: u64,
    ) -> Vec<Notice> {
        let mut found = Vec::new();
        for feed in feeds {
            self.titles.insert(feed.playlist_id.clone(), feed.title.clone());
            let current = feed.entries.iter().map(|e| e.id.clone()).collect();
            let Some(previous) = self.seen.insert(feed.playlist_id.clone(), current) else {
                continue;
            };
            for entry in &feed.entries {
                if previous.contains(&entry.id)
                    || entry.mine
                    || now.saturating_sub(entry.at_ms) > NEWS_MS
                {
                    continue;
                }
                match &entry.what {
                    What::Joined if prefs.friend_joined => {
                        let day = now / DAY_MS;
                        self.joined.retain(|(_, told)| *told == day);
                        if self.joined.insert((entry.author.clone(), day))
                            && self.allow(&entry.author, now)
                        {
                            found.push(Notice::Joined {
                                name: entry.name.clone(),
                                playlist: feed.title.clone(),
                            });
                        }
                    }
                    What::Added(titles)
                        if prefs.new_tracks
                            && !prefs.muted_playlists.contains(&feed.playlist_id) =>
                    {
                        self.pending
                            .entry((feed.playlist_id.clone(), entry.author.clone()))
                            .or_insert_with(|| Pending {
                                since: now,
                                name: entry.name.clone(),
                                titles: Vec::new(),
                            })
                            .titles
                            .extend(titles.iter().cloned());
                    }
                    _ => {}
                }
            }
        }
        found
    }

    /// To call regularly: tells the grouped additions and a lasting loss of connection.
    pub fn tick(
        &mut self,
        connection: Connection,
        prefs: &NotificationSettings,
        now: u64,
    ) -> Vec<Notice> {
        let mut found = Vec::new();
        let due: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, p)| now.saturating_sub(p.since) >= ADDS_WINDOW_MS)
            .map(|(key, _)| key.clone())
            .collect();
        for key in due {
            let Some(pending) = self.pending.remove(&key) else {
                continue;
            };
            if pending.titles.is_empty() || !self.allow(&key.1, now) {
                continue;
            }
            found.push(Notice::Added {
                name: pending.name,
                playlist: self.titles.get(&key.0).cloned().unwrap_or_default(),
                count: pending.titles.len(),
                titles: pending.titles.into_iter().take(2).collect(),
            });
        }
        if connection.connected || !connection.has_peers || !connection.online {
            self.offline_since = None;
            self.offline_told = false;
        } else {
            let since = *self.offline_since.get_or_insert(now);
            if !self.offline_told
                && now.saturating_sub(since) >= OFFLINE_AFTER_MS
                && prefs.connection_lost
            {
                self.offline_told = true;
                found.push(Notice::Offline { unsent: connection.unsent });
            }
        }
        found
    }

    fn allow(
        &mut self,
        who: &str,
        now: u64,
    ) -> bool {
        self.last_sent.retain(|_, at| now.saturating_sub(*at) < PER_FRIEND_MS);
        if self.last_sent.contains_key(who) {
            return false;
        }
        self.last_sent.insert(who.to_owned(), now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 10 * DAY_MS;

    fn entry(
        id: &str,
        what: What,
    ) -> Entry {
        Entry {
            id: id.into(),
            author: "key".into(),
            name: "Lea".into(),
            mine: false,
            at_ms: NOW,
            what,
        }
    }

    fn feed(entries: Vec<Entry>) -> [Feed; 1] {
        [Feed { playlist_id: "p".into(), title: "Road trip".into(), entries }]
    }

    fn quiet() -> Connection {
        Connection { has_peers: false, connected: false, online: true, unsent: 0 }
    }

    #[test]
    fn what_is_there_at_first_is_not_news_and_a_friend_is_told_once_a_day() {
        let (mut watcher, prefs) = (Watcher::default(), NotificationSettings::default());
        let first = feed(vec![entry("a", What::Joined)]);
        assert!(watcher.observe(&first, &prefs, NOW).is_empty());
        let next = feed(vec![entry("a", What::Joined), entry("b", What::Joined)]);
        assert_eq!(watcher.observe(&next, &prefs, NOW).len(), 1);
        let again = feed(vec![entry("c", What::Joined)]);
        assert!(watcher.observe(&again, &prefs, NOW + PER_FRIEND_MS * 2).is_empty());
    }

    #[test]
    fn additions_are_grouped_over_five_minutes() {
        let (mut watcher, prefs) = (Watcher::default(), NotificationSettings::default());
        watcher.observe(&feed(vec![]), &prefs, NOW);
        let one = entry("a", What::Added(vec!["One".into()]));
        let two = entry("b", What::Added(vec!["Two".into(), "Three".into()]));
        watcher.observe(&feed(vec![one.clone()]), &prefs, NOW);
        watcher.observe(&feed(vec![one, two]), &prefs, NOW + 1_000);
        assert!(watcher.tick(quiet(), &prefs, NOW + 2_000).is_empty());
        assert_eq!(
            watcher.tick(quiet(), &prefs, NOW + ADDS_WINDOW_MS),
            [Notice::Added {
                name: "Lea".into(),
                playlist: "Road trip".into(),
                titles: vec!["One".into(), "Two".into()],
                count: 3,
            }]
        );
    }

    #[test]
    fn a_cut_is_told_once_after_a_minute() {
        let (mut watcher, prefs) = (Watcher::default(), NotificationSettings::default());
        let cut = Connection { has_peers: true, unsent: 2, ..quiet() };
        assert!(watcher.tick(cut, &prefs, NOW).is_empty());
        assert_eq!(
            watcher.tick(cut, &prefs, NOW + OFFLINE_AFTER_MS),
            [Notice::Offline { unsent: 2 }]
        );
        assert!(watcher.tick(cut, &prefs, NOW + OFFLINE_AFTER_MS * 3).is_empty());
    }
}
