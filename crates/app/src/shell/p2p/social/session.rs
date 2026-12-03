//! Start, join, decline and leave a synchronized listening session.

use super::*;

impl AppShell {
    /// Starts a listening session and invites these friends.
    pub(in crate::shell) fn start_listening(
        &mut self,
        friends: Vec<PublicKey>,
        shared_control: bool,
        playlist: Option<PlaylistId>,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.node_service() else {
            return;
        };
        let title = playlist
            .and_then(|id| self.sharing.playlists().iter().find(|p| p.id == id))
            .map(|p| p.title.clone())
            .or_else(|| self.now_playing().map(|n| n.title))
            .unwrap_or_else(|| t!("listen-title"));
        let rights = if shared_control { GuestRights::ALL } else { GuestRights::HOST_ONLY };
        let task = cx.background_executor().spawn(async move {
            let node = service.node();
            let id = service.block_on(node.start_listening(&title, playlist, rights))?;
            let mut offline = 0;
            for f in friends {
                if node.invite_to_listen(f).is_err() {
                    offline += 1;
                }
            }
            Ok::<_, mixtape_p2p::Error>((id, offline))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok((_, offline)) => {
                        shell.social.published = None;
                        shell.social.message = (offline > 0)
                            .then(|| (false, t!("listen-invite-offline", count = offline)));
                        if let Some(s) = shell.node_service() {
                            shell.social.listen = s.node().listening();
                        }
                        shell.navigate(Screen::Listen, cx);
                    }
                    Err(e) => shell.social.message = Some((false, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn join_listening(
        &mut self,
        invite: ListenInvite,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.node_service() else {
            return;
        };
        self.social.toasts.retain(|i| i.session != invite.session);
        let task = cx
            .background_executor()
            .spawn(async move { service.block_on(service.node().join_listening(invite)) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(()) => {
                        shell.social.following = None;
                        if let Some(s) = shell.node_service() {
                            shell.social.listen = s.node().listening();
                        }
                        shell.navigate(Screen::Listen, cx);
                    }
                    Err(e) => shell.social.message = Some((false, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn decline_listening(
        &mut self,
        invite: &ListenInvite,
        cx: &mut Context<Self>,
    ) {
        self.social.toasts.retain(|i| i.session != invite.session);
        if let Some(s) = self.node_service() {
            s.node().decline_listen_invite(&invite.session);
        }
        cx.notify();
    }

    pub(in crate::shell) fn leave_listening(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.node_service() {
            s.node().leave_listening();
            self.social.listen = None;
            self.social.following = None;
            self.social.published = None;
        }
        cx.notify();
    }

    pub(super) fn copy_listen_link(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.node_service() else { return };
        match s.node().listen_link(LISTEN_LINK_TTL) {
            Ok(link) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
                self.social.message = Some((true, t!("share-copied")));
            }
            Err(e) => self.social.message = Some((false, e.to_string())),
        }
        cx.notify();
    }

    pub(in crate::shell) fn open_start_listen(
        &mut self,
        preselect: Option<PublicKey>,
        playlist: Option<PlaylistId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.node_service() {
            self.social.friends = s.node().friends();
        }
        let selected = match preselect {
            Some(u) => vec![u],
            None => self.social.friends.iter().filter(|f| f.online()).map(|f| f.user).collect(),
        };
        self.social.message = None;
        self.open_modal(
            Modal::StartListen { selected, shared_control: false, playlist },
            window,
            cx,
        );
    }
}
