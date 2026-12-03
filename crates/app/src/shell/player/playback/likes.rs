//! Liked tracks from the player.

use super::*;

impl AppShell {
    /// Is the current track liked?
    pub(in crate::shell) fn is_liked(&self) -> bool {
        self.queue.current().is_some_and(|t| self.likes.contains(t))
    }

    /// Heart button: likes the current track (with its metadata and cover), or unlikes it.
    pub(in crate::shell) fn toggle_like(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.queue.current().cloned() else {
            return;
        };
        let Some(track) = self.enrich(&current) else {
            self.playback.playback_error = Some(t!("like-local-unsupported"));
            cx.notify();
            return;
        };
        self.ensure_catalog(&track);
        if let Err(e) = self.likes.toggle(track) {
            self.settings_error = Some(e);
        }
        cx.notify();
    }

    /// IDs of liked tracks: local ones first, then YouTube Music and Spotify, without duplicates.
    pub(in crate::shell) fn liked_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.likes.tracks().iter().map(|t| t.id.clone()).collect();
        if let Some(crate::shell::ytmusic::View::Ready(lib)) = &self.browse.library {
            ids.extend(lib.liked.iter().map(|s| s.video_id.clone()));
        }
        if let Some(crate::shell::ytmusic::View::Ready(lib)) = &self.services.spotify_state.library
        {
            ids.extend(lib.liked.iter().cloned());
        }
        let mut seen = std::collections::HashSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        ids
    }
}
