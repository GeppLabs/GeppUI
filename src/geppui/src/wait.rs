//! For how long something that a person can press takes nothing. The time comes from the caller.
use std::time::Duration;

#[cfg(test)]
mod tests;

/// The time since something happened, in milliseconds of the caller's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wait {
    since: f64,
    lasts: f64,
}

impl Wait {
    /// It lasts `lasts` milliseconds, one at least, from `now` on.
    pub(crate) fn new(now: f64, lasts: f64) -> Self {
        Self { since: now, lasts }
    }

    pub(crate) fn is_over(&self, now: f64) -> bool {
        now - self.since >= self.lasts
    }

    /// What is still to come, and a millisecond at least: a timer may be a little early.
    pub(crate) fn rest(&self, now: f64) -> Duration {
        let rest = (self.lasts - (now - self.since)).clamp(1.0, self.lasts);
        Duration::from_secs_f64(rest / 1000.0)
    }
}
