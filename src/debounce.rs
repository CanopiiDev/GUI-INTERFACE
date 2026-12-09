//! Delays autosave until the user has stopped changing things for a moment.

use std::time::{Duration, Instant};

/// Tracks "something changed" and says when it is time to save: only after
/// `delay` has passed without any further change. Time is passed in, which
/// keeps this easy to test.
#[derive(Debug)]
pub struct Debouncer {
    delay: Duration,
    /// When the most recent change happened, if a save is pending.
    dirty_since: Option<Instant>,
}

impl Debouncer {
    /// A debouncer that waits `delay` after the last change.
    pub fn new(delay: Duration) -> Self {
        Self {
            delay,
            dirty_since: None,
        }
    }

    /// Records a change at `now`, restarting the wait.
    pub fn mark_dirty(&mut self, now: Instant) {
        self.dirty_since = Some(now);
    }

    /// Returns `true` exactly once when the wait is over; the caller saves then.
    pub fn take_due(&mut self, now: Instant) -> bool {
        match self.dirty_since {
            Some(t) if now.saturating_duration_since(t) >= self.delay => {
                self.dirty_since = None;
                true
            }
            _ => false,
        }
    }

    /// How long until a pending save is due (for scheduling a repaint).
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.dirty_since
            .map(|t| self.delay.saturating_sub(now.saturating_duration_since(t)))
    }

    /// Clears any pending save and says whether there was one
    /// (used on exit to save immediately).
    pub fn flush(&mut self) -> bool {
        self.dirty_since.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn due_once_after_delay() {
        let t0 = Instant::now();
        let mut d = Debouncer::new(Duration::from_millis(500));
        assert!(!d.take_due(t0));
        d.mark_dirty(t0);
        assert!(!d.take_due(t0 + Duration::from_millis(499)));
        assert_eq!(
            d.remaining(t0 + Duration::from_millis(200)),
            Some(Duration::from_millis(300))
        );
        assert!(d.take_due(t0 + Duration::from_millis(500)));
        assert!(!d.take_due(t0 + Duration::from_millis(900)));
        assert_eq!(d.remaining(t0), None);
    }

    #[test]
    fn re_mark_restarts_timer() {
        let t0 = Instant::now();
        let mut d = Debouncer::new(Duration::from_millis(500));
        d.mark_dirty(t0);
        d.mark_dirty(t0 + Duration::from_millis(400));
        assert!(!d.take_due(t0 + Duration::from_millis(600)));
        assert!(d.take_due(t0 + Duration::from_millis(900)));
    }

    #[test]
    fn flush_reports_pending() {
        let mut d = Debouncer::new(Duration::from_millis(500));
        assert!(!d.flush());
        d.mark_dirty(Instant::now());
        assert!(d.flush());
        assert!(!d.flush());
    }
}
