//! Small, non-blocking messages ("Couldn't save …") shown in a corner.

use std::time::{Duration, Instant};

/// How long a notice stays on screen.
pub const NOTICE_LIFETIME: Duration = Duration::from_secs(6);

/// The kind of notice, which decides its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

/// One message.
#[derive(Clone, Debug)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
    pub created: Instant,
}

/// The queue of messages currently shown.
#[derive(Debug, Default)]
pub struct Notices {
    items: Vec<Notice>,
}

impl Notices {
    /// Adds a message, timestamped now.
    pub fn push(&mut self, kind: NoticeKind, text: impl Into<String>) {
        self.push_at(kind, text, Instant::now());
    }

    /// Adds a message with an explicit timestamp (used by tests).
    pub fn push_at(&mut self, kind: NoticeKind, text: impl Into<String>, created: Instant) {
        self.items.push(Notice {
            kind,
            text: text.into(),
            created,
        });
    }

    /// Drops messages older than [`NOTICE_LIFETIME`].
    pub fn retain_fresh(&mut self, now: Instant) {
        self.items
            .retain(|n| now.saturating_duration_since(n.created) < NOTICE_LIFETIME);
    }

    /// How long until the oldest message disappears (to schedule a repaint).
    pub fn next_expiry(&self, now: Instant) -> Option<Duration> {
        self.items
            .iter()
            .map(|n| NOTICE_LIFETIME.saturating_sub(now.saturating_duration_since(n.created)))
            .min()
    }

    /// The messages, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Notice> {
        self.items.iter()
    }

    /// Removes the message at `index` (the × button). Out-of-range is ignored.
    pub fn dismiss(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }

    /// `true` when nothing is shown.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn notices_expire_after_six_seconds() {
        let t0 = Instant::now();
        let mut n = Notices::default();
        n.push_at(NoticeKind::Error, "boom", t0);
        n.push_at(NoticeKind::Info, "later", t0 + Duration::from_secs(3));
        n.retain_fresh(t0 + Duration::from_secs(6));
        let texts: Vec<&str> = n.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texts, ["later"]);
    }

    #[test]
    fn next_expiry_is_oldest_notice() {
        let t0 = Instant::now();
        let mut n = Notices::default();
        assert_eq!(n.next_expiry(t0), None);
        n.push_at(NoticeKind::Info, "a", t0);
        n.push_at(NoticeKind::Info, "b", t0 + Duration::from_secs(2));
        assert_eq!(
            n.next_expiry(t0 + Duration::from_secs(1)),
            Some(Duration::from_secs(5))
        );
    }

    #[test]
    fn dismiss_removes_one() {
        let mut n = Notices::default();
        n.push(NoticeKind::Info, "a");
        n.push(NoticeKind::Info, "b");
        n.dismiss(0);
        assert_eq!(n.iter().next().unwrap().text, "b");
        n.dismiss(5); // out of range: ignored
    }
}
