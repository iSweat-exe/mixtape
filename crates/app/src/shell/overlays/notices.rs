//! Notices: short messages stacked at the top right, each disappearing after four seconds.
//! (Listen invitations have their own, interactive stack.)

use std::time::{Duration, Instant};

use mixtape_ui::components::{Toast, Tone};
use mixtape_ui::gpui::*;

use crate::shell::AppShell;

/// How long a notice stays on screen.
pub(in crate::shell) const NOTICE_TTL: Duration = Duration::from_secs(4);
/// Beyond this, the oldest notices go first.
const MAX_NOTICES: usize = 4;

#[derive(Debug, Clone)]
pub(in crate::shell) struct Notice {
    pub tone: Tone,
    pub title: String,
    pub body: Option<String>,
    pub since: Instant,
}

impl Notice {
    /// Time left, from 1 (just shown) to 0 (gone).
    fn remaining(
        &self,
        now: Instant,
    ) -> f32 {
        let spent = now.saturating_duration_since(self.since).as_secs_f32();
        (1.0 - spent / NOTICE_TTL.as_secs_f32()).clamp(0.0, 1.0)
    }
}

/// Adds `notice`, dropping the oldest ones if the stack is full.
pub(in crate::shell) fn stack(
    notices: &mut Vec<Notice>,
    notice: Notice,
) {
    notices.push(notice);
    if notices.len() > MAX_NOTICES {
        let excess = notices.len() - MAX_NOTICES;
        notices.drain(..excess);
    }
}

/// Removes the notices past their delay; `true` if one went away.
pub(in crate::shell) fn expire(
    notices: &mut Vec<Notice>,
    now: Instant,
) -> bool {
    let before = notices.len();
    notices.retain(|n| now.saturating_duration_since(n.since) < NOTICE_TTL);
    notices.len() != before
}

impl AppShell {
    /// Shows a message for four seconds.
    pub(in crate::shell) fn notify_user(
        &mut self,
        tone: Tone,
        title: impl Into<String>,
        body: Option<String>,
        cx: &mut Context<Self>,
    ) {
        stack(&mut self.notices, Notice { tone, title: title.into(), body, since: Instant::now() });
        cx.notify();
    }

    /// Clears the expired notices; called by every tick.
    pub(in crate::shell) fn notices_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if expire(&mut self.notices, Instant::now()) {
            cx.notify();
        }
    }

    pub(in crate::shell) fn notice_layer(
        &self,
        window: &mut Window,
    ) -> Option<AnyElement> {
        if self.notices.is_empty() {
            return None;
        }
        // The timer bar moves smoothly: one draw per frame while a notice is shown.
        window.request_animation_frame();
        let now = Instant::now();
        Some(
            div()
                .absolute()
                .right(px(24.0))
                .top(px(56.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(self.notices.iter().map(|n| {
                    let toast = Toast::new(n.tone, n.title.clone()).remaining(n.remaining(now));
                    match &n.body {
                        Some(body) => toast.body(body.clone()),
                        None => toast,
                    }
                }))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use mixtape_ui::components::Tone;

    use super::{MAX_NOTICES, NOTICE_TTL, Notice, expire, stack};

    fn notice(since: Instant) -> Notice {
        Notice { tone: Tone::Info, title: "t".into(), body: None, since }
    }

    #[test]
    fn notices_disappear_after_four_seconds() {
        let start = Instant::now();
        let mut list = vec![notice(start)];
        assert!(!expire(&mut list, start + Duration::from_secs(3)));
        assert_eq!(list.len(), 1);
        assert!(expire(&mut list, start + NOTICE_TTL));
        assert!(list.is_empty());
    }

    #[test]
    fn oldest_notices_make_room() {
        let now = Instant::now();
        let mut list = Vec::new();
        for i in 0..=MAX_NOTICES {
            let mut n = notice(now);
            n.title = i.to_string();
            stack(&mut list, n);
        }
        assert_eq!(list.len(), MAX_NOTICES);
        assert_eq!(list[0].title, "1");
    }

    #[test]
    fn timer_goes_from_full_to_empty() {
        let start = Instant::now();
        let n = notice(start);
        assert!((n.remaining(start) - 1.0).abs() < 1e-6);
        assert!((n.remaining(start + NOTICE_TTL / 2) - 0.5).abs() < 1e-3);
        assert_eq!(n.remaining(start + NOTICE_TTL * 2), 0.0);
    }
}
