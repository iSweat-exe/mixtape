//! Notifications : envoi au système (avec limite par émetteur), repérage des
//! nouveautés d'une playlist, regroupement des ajouts.

use super::*;

impl AppShell {
    pub(in crate::shell) fn notify(
        &mut self,
        who: Option<(String, PublicKey)>,
        title: String,
        body: String,
    ) {
        let prefs = self.settings.notifications.clone();
        let now = now_ms();
        if who
            .as_ref()
            .is_some_and(|(_, user)| self.social.muted.contains(user))
        {
            return;
        }
        let key = match &who {
            Some((_, user)) => user.to_string(),
            None => format!("title:{title}"),
        };
        if throttled(&mut self.social.last_sent, key, now) {
            return;
        }
        self.social.recent.insert(
            0,
            Sent {
                who,
                title: title.clone(),
                body: body.clone(),
                at_ms: now,
            },
        );
        self.social.recent.truncate(5);
        if prefs.quiet_while_playing && self.is_playing() {
            return;
        }
        crate::notify::show(title, body);
    }

    pub(super) fn on_listen_invite(&mut self, invite: ListenInvite, cx: &mut Context<Self>) {
        if !self
            .social
            .toasts
            .iter()
            .any(|i| i.session == invite.session)
        {
            self.social.toasts.push(invite.clone());
        }
        if self.settings.notifications.listen_invites {
            let name = invite
                .host_pseudo
                .clone()
                .unwrap_or_else(|| invite.host_user.fmt_short().to_string());
            self.notify(
                Some((name.clone(), invite.host_user)),
                t!("notif-listen-title", name = name),
                t!("notif-listen-body", title = invite.title.clone()),
            );
        }
        cx.notify();
    }

    /// Repère les nouveautés d'une playlist (arrivées, ajouts) pour les notifier.
    pub(super) fn check_activity(&mut self, id: PlaylistId) {
        let Some(service) = self.node_service() else {
            return;
        };
        let me = service.node().identity().user();
        let items = service.node().activity(&id);
        let current: HashSet<String> = items.iter().map(|a| a.id.clone()).collect();
        // Premier relevé de cette playlist : tout est déjà « vu », rien à notifier.
        let previous = self.social.seen.insert(id, current);
        let title = self
            .sharing
            .playlists()
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.title.clone())
            .unwrap_or_default();
        let prefs = self.settings.notifications.clone();
        let fresh: Vec<Activity> = match &previous {
            Some(prev) => items
                .iter()
                .filter(|a| !prev.contains(&a.id))
                .cloned()
                .collect(),
            None => Vec::new(),
        };
        if matches!(self.screen, Screen::SharedActivity(s) if s == id) {
            self.social.activity.insert(id, items);
        }
        let now = now_ms();
        for a in fresh {
            if a.author == me || now.saturating_sub(a.at_ms) > 3_600_000 {
                continue;
            }
            let name = person(a.author_pseudo.as_deref(), &a.author);
            match a.kind {
                ActivityKind::Joined if prefs.friend_joined => {
                    let today = Local::now();
                    let (year, day) = (today.year(), today.ordinal());
                    self.social
                        .joined_today
                        .retain(|k| (k.1, k.2) == (year, day));
                    if self
                        .social
                        .joined_today
                        .insert((a.author.to_string(), year, day))
                    {
                        self.notify(
                            Some((name.clone(), a.author)),
                            t!("notif-joined-title", name = name, playlist = title.clone()),
                            t!("notif-joined-body"),
                        );
                    }
                }
                ActivityKind::Added(tracks)
                    if prefs.new_tracks && !prefs.muted_playlists.contains(&id.to_string()) =>
                {
                    let entry = self
                        .social
                        .pending_adds
                        .entry((id, *a.author.as_bytes()))
                        .or_insert_with(|| (now, name.clone(), a.author, Vec::new()));
                    entry.3.extend(tracks.iter().map(track_title));
                }
                _ => {}
            }
        }
    }

    /// Titres ajoutés : une notification par ami et par playlist toutes les 5 min.
    pub(super) fn flush_adds(&mut self) {
        let now = now_ms();
        let due: Vec<_> = self
            .social
            .pending_adds
            .iter()
            .filter(|(_, (since, ..))| now.saturating_sub(*since) >= ADDS_WINDOW_MS)
            .map(|(k, _)| *k)
            .collect();
        for k in due {
            let Some((_, name, user, titles)) = self.social.pending_adds.remove(&k) else {
                continue;
            };
            let playlist = self
                .sharing
                .playlists()
                .iter()
                .find(|p| p.id == k.0)
                .map(|p| p.title.clone())
                .unwrap_or_default();
            let list = match titles.as_slice() {
                [] => continue,
                [a] => a.clone(),
                [a, b] => t!("notif-two", a = a.clone(), b = b.clone()),
                [a, b, rest @ ..] => {
                    t!(
                        "notif-many",
                        a = a.clone(),
                        b = b.clone(),
                        count = rest.len()
                    )
                }
            };
            self.notify(
                Some((name.clone(), user)),
                t!("notif-added-title", name = name, count = titles.len()),
                t!("notif-added-body", list = list, playlist = playlist),
            );
        }
    }

    pub(super) fn check_connection(&mut self, node: &mixtape_sync::Node) {
        let known = self.sharing.playlists().iter().any(|p| p.devices.len() > 1);
        let connected = node.connected_devices() > 0;
        let now = now_ms();
        if connected || !known || !node.is_online() {
            if connected && let Some(since) = self.social.offline_since.take() {
                // Retour après une vraie coupure : on retient la période.
                if now.saturating_sub(since) > 30_000 {
                    self.social.last_offline = Some((since, now));
                }
            }
            self.social.offline_since = None;
            self.social.offline_notified = false;
            return;
        }
        let since = *self.social.offline_since.get_or_insert(now);
        if !self.social.offline_notified
            && now.saturating_sub(since) >= OFFLINE_AFTER_MS
            && self.settings.notifications.connection_lost
        {
            self.social.offline_notified = true;
            self.notify(
                None,
                t!("notif-offline-title"),
                t!("notif-offline-body", count = node.unsent_edits()),
            );
        }
    }
}

/// Même émetteur notifié il y a moins d'une minute ? Sinon note l'envoi. Les
/// entrées périmées sont purgées au passage : la table reste petite.
fn throttled(last: &mut HashMap<String, u64>, key: String, now: u64) -> bool {
    last.retain(|_, at| now.saturating_sub(*at) < PER_FRIEND_MS);
    if last.contains_key(&key) {
        return true;
    }
    last.insert(key, now);
    false
}

#[cfg(test)]
mod tests {
    use super::{PER_FRIEND_MS, throttled};
    use std::collections::HashMap;

    #[test]
    fn notifications_are_throttled_per_sender_and_pruned() {
        let mut last = HashMap::new();
        assert!(!throttled(&mut last, "ami".into(), 1_000));
        assert!(throttled(&mut last, "ami".into(), 30_000));
        // Un autre émetteur passe.
        assert!(!throttled(&mut last, "title:Hors ligne".into(), 30_000));
        // Une minute plus tard : de nouveau permis, et l'ancienne entrée est purgée.
        assert!(!throttled(&mut last, "ami".into(), 1_000 + PER_FRIEND_MS));
        assert!(!throttled(&mut last, "autre".into(), 200_000));
        assert_eq!(last.len(), 1);
    }
}
