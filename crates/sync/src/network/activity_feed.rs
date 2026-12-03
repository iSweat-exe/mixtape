//! Fil d'activité d'une playlist, côté nœud : les modifications du document
//! (`mixtape_share::activity`) et les écoutes faites ensemble.

// ── Fil d'activité, côté nœud ─────────────────────────────────────────────

use crate::acl::PlaylistId;
use crate::node::Node;
use crate::{Activity, ActivityKind, Error, Result as SyncResult};

impl Node {
    /// Fil d'activité d'une playlist, écoutes faites ensemble comprises.
    pub fn activity(
        &self,
        id: &PlaylistId,
    ) -> Vec<Activity> {
        let st = self.inner.lock();
        let Some(e) = st.playlists.get(id) else {
            return Vec::new();
        };
        let mut out = e.pl.activity();
        for (n, l) in
            st.social.listens.iter().filter(|l| l.playlist.as_ref() == Some(id)).enumerate()
        {
            for user in &l.users {
                out.push(Activity {
                    id: format!("listen-{n}-{user}"),
                    author: *user,
                    author_pseudo: e.pl.pseudo_of(user),
                    at_ms: l.started_ms,
                    kind: ActivityKind::ListenedTogether {
                        title: l.title.clone(),
                        minutes: l.minutes,
                    },
                    undo: None,
                });
            }
        }
        out.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then(b.id.cmp(&a.id)));
        out
    }

    /// Annule une modification du fil d'activité.
    pub fn undo(
        &self,
        id: &PlaylistId,
        activity: &str,
    ) -> SyncResult<()> {
        let undo = self
            .activity(id)
            .into_iter()
            .find(|a| a.id == activity)
            .and_then(|a| a.undo)
            .ok_or(Error::OutOfRange)?;
        self.edit(id, |pl| pl.undo(&undo))
    }
}
