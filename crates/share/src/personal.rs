//! What the devices of one person tell each other: likes, listens, positions and settings.
//!
//! A [`Ledger`] is a set of keyed items, each with the time it was last changed. Two devices
//! exchange what the other lacks and keep, for each key, the most recent: whatever the order
//! and the number of exchanges, they end up with the same items. A deleted item keeps its
//! place without a value, or the other device would bring it back.
//!
//! Values are text this model does not read. An item written by a newer version of the
//! application is therefore kept and passed on as it is.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// When it was changed, in milliseconds since the Unix epoch (by this person's clocks).
    pub stamp: u64,
    /// `None`: deleted.
    pub value: Option<String>,
}

pub type Items = BTreeMap<String, Item>;

/// Which version of an item a device has.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Version {
    stamp: u64,
    /// Decides between two changes made at the same time.
    tag: String,
}

/// Items made from data that carries its own time. The time says it all: two devices may write
/// the same listen in slightly different ways, and must not send it back and forth for that.
pub const LISTEN: &str = "listen/";
pub const EPISODE: &str = "episode/";

/// The versions a device has, by key.
pub type Have = BTreeMap<String, Version>;

/// Keys are spread over this many groups, whose digests are compared first: two devices that
/// agree exchange a few kilobytes, however long the history.
const BUCKETS: usize = 256;

/// First characters of the BLAKE3 digest of a text.
pub fn short_hash(text: &str) -> String {
    let mut hash = crate::codec::hex(blake3::hash(text.as_bytes()).as_bytes());
    hash.truncate(16);
    hash
}

fn bucket(key: &str) -> u8 {
    blake3::hash(key.as_bytes()).as_bytes()[0]
}

impl Item {
    fn version(
        &self,
        key: &str,
    ) -> Version {
        let timed = key.starts_with(LISTEN) || key.starts_with(EPISODE);
        // A deletion loses against a change made in the same millisecond.
        let tag = self.value.as_deref().filter(|_| !timed).map(short_hash).unwrap_or_default();
        Version { stamp: self.stamp, tag }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Ledger {
    items: Items,
}

impl Ledger {
    pub fn items(&self) -> &Items {
        &self.items
    }

    pub fn get(
        &self,
        key: &str,
    ) -> Option<&Item> {
        self.items.get(key)
    }

    /// The items whose key starts with `prefix`.
    pub fn under<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a Item)> {
        self.items
            .range(prefix.to_owned()..)
            .take_while(move |(key, _)| key.starts_with(prefix))
            .map(|(key, item)| (key.as_str(), item))
    }

    /// A change made on this device. It wins over what is known, even when the clock of the
    /// other device is ahead.
    pub fn change(
        &mut self,
        key: String,
        value: Option<String>,
        now: u64,
    ) {
        let known = self.items.get(&key).map_or(0, |item| item.stamp.saturating_add(1));
        self.items.insert(key, Item { stamp: now.max(known), value });
    }

    /// Puts an item as it is.
    pub fn put(
        &mut self,
        key: String,
        item: Item,
    ) {
        self.items.insert(key, item);
    }

    /// One digest per group of keys; empty for a group without any.
    pub fn digests(&self) -> Vec<String> {
        let mut hashers: Vec<Option<blake3::Hasher>> = vec![None; BUCKETS];
        for (key, item) in &self.items {
            let version = item.version(key);
            let hasher = hashers[usize::from(bucket(key))].get_or_insert_default();
            for part in [key.as_str(), &version.stamp.to_string(), &version.tag] {
                hasher.update(&(part.len() as u64).to_le_bytes());
                hasher.update(part.as_bytes());
            }
        }
        hashers
            .into_iter()
            .map(|h| {
                h.map_or_else(String::new, |h| crate::codec::hex(&h.finalize().as_bytes()[..16]))
            })
            .collect()
    }

    /// The groups in which another device, which sent these digests, has something else.
    pub fn differing(
        &self,
        theirs: &[String],
    ) -> Vec<u8> {
        let mine = self.digests();
        let differs = |i: &u8| theirs.get(usize::from(*i)) != mine.get(usize::from(*i));
        (0..=u8::MAX).filter(differs).collect()
    }

    /// The versions known in these groups.
    pub fn have(
        &self,
        buckets: &[u8],
    ) -> Have {
        self.items
            .iter()
            .filter(|(key, _)| buckets.contains(&bucket(key)))
            .map(|(key, item)| (key.clone(), item.version(key)))
            .collect()
    }

    /// What a device that has `theirs` lacks in these groups.
    pub fn missing(
        &self,
        buckets: &[u8],
        theirs: &Have,
    ) -> Items {
        self.items
            .iter()
            .filter(|(key, _)| buckets.contains(&bucket(key)))
            .filter(|(key, item)| theirs.get(*key).is_none_or(|v| *v < item.version(key)))
            .map(|(key, item)| (key.clone(), item.clone()))
            .collect()
    }

    /// Takes in what another device sent; returns the keys that changed here.
    pub fn merge(
        &mut self,
        items: Items,
    ) -> Vec<String> {
        let mut changed = Vec::new();
        for (key, item) in items {
            if self.items.get(&key).is_none_or(|mine| mine.version(&key) < item.version(&key)) {
                changed.push(key.clone());
                self.items.insert(key, item);
            }
        }
        changed
    }
}

/// The side of the application that holds the data: the transport asks it what to send and
/// hands it what was received. Both may read and write files.
pub trait Personal: Send + Sync {
    fn ledger(&self) -> Ledger;
    fn take_in(
        &self,
        items: Items,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange(
        a: &mut Ledger,
        b: &mut Ledger,
    ) -> usize {
        let buckets = a.differing(&b.digests());
        let to_a = b.missing(&buckets, &a.have(&buckets));
        let to_b = a.missing(&buckets, &b.have(&buckets));
        let sent = to_a.len() + to_b.len();
        a.merge(to_a);
        b.merge(to_b);
        sent
    }

    fn text(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    #[test]
    fn two_devices_end_up_alike_and_then_say_nothing_more() {
        let (mut a, mut b) = (Ledger::default(), Ledger::default());
        for i in 0..1000 {
            a.change(format!("a/{i}"), text("x"), i);
            b.change(format!("b/{i}"), text("y"), i);
        }
        a.change("same".into(), text("from a"), 5_000);
        b.change("same".into(), text("from b"), 5_001);
        assert_eq!(exchange(&mut a, &mut b), 2001);
        assert_eq!(a, b);
        assert_eq!(a.get("same").unwrap().value, text("from b"));
        assert_eq!(exchange(&mut a, &mut b), 0);
        // One change is all that travels.
        a.change("a/7".into(), None, 9_000);
        assert_eq!(exchange(&mut a, &mut b), 1);
        assert_eq!(b.get("a/7").unwrap().value, None);
    }

    #[test]
    fn a_deletion_is_not_undone_by_a_device_that_was_away() {
        let (mut a, mut b) = (Ledger::default(), Ledger::default());
        a.change("like".into(), text("x"), 10);
        exchange(&mut a, &mut b);
        a.change("like".into(), None, 20);
        exchange(&mut b, &mut a);
        assert_eq!(b.get("like").unwrap().value, None);
        // Liked again on the device whose clock is late: the last action still wins.
        b.change("like".into(), text("x"), 3);
        exchange(&mut a, &mut b);
        assert_eq!(a.get("like").unwrap().value, text("x"));
    }

    #[test]
    fn changes_of_the_same_moment_are_settled_the_same_way_everywhere() {
        let (mut a, mut b) = (Ledger::default(), Ledger::default());
        a.change("k".into(), text("one"), 10);
        b.change("k".into(), text("two"), 10);
        a.change("gone".into(), None, 10);
        b.change("gone".into(), text("kept"), 10);
        exchange(&mut a, &mut b);
        assert_eq!(a, b);
        assert_eq!(a.get("gone").unwrap().value, text("kept"));
    }

    #[test]
    fn a_listen_written_in_two_ways_does_not_travel_forever() {
        let (mut a, mut b) = (Ledger::default(), Ledger::default());
        a.change("listen/1".into(), text("{}"), 10);
        b.change("listen/1".into(), text("{\"new\":1}"), 10);
        assert_eq!(exchange(&mut a, &mut b), 0);
    }

    #[test]
    fn keys_are_found_by_prefix() {
        let mut a = Ledger::default();
        for key in ["like/a", "like/b", "likes", "podcast/c"] {
            a.change(key.into(), text(""), 1);
        }
        assert_eq!(a.under("like/").map(|(k, _)| k).collect::<Vec<_>>(), ["like/a", "like/b"]);
    }
}
