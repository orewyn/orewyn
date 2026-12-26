//! A limit on how often something happens, counted in windows of time.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long one window is.
const WINDOW: Duration = Duration::from_secs(10);

/// What a window says to one more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    /// It may happen.
    Yes,
    /// It may not, and it is the first of this window that may not: say so.
    FirstRefusal,
    /// It may not.
    No,
}

/// How often something happened in the window that runs.
#[derive(Debug, Default)]
pub(crate) struct Window {
    since: Option<Instant>,
    count: u32,
}

impl Window {
    /// Counts one at `now`; `limit` of them pass in each window of 10 seconds.
    pub(crate) fn pass(&mut self, now: Instant, limit: u32) -> Pass {
        if self
            .since
            .is_none_or(|at| now.saturating_duration_since(at) >= WINDOW)
        {
            *self = Self {
                since: Some(now),
                count: 0,
            };
        }
        self.count = self.count.saturating_add(1);
        match self.count {
            n if n <= limit => Pass::Yes,
            n if n == limit.saturating_add(1) => Pass::FirstRefusal,
            _ => Pass::No,
        }
    }
}

/// A log line that a peer can cause without limit: it is told once a window
/// ([ADR-0619](../../../docs/adr/ADR-0619-peers-cannot-fill-the-log-or-the-login-table.md)).
#[derive(Debug, Default)]
pub(crate) struct Quiet(Mutex<Window>);

impl Quiet {
    /// Whether to write the line now.
    pub(crate) fn tell(&self) -> bool {
        let mut window = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        window.pass(Instant::now(), 1) == Pass::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_takes_its_limit_and_the_next_one_again() {
        let (mut window, start) = (Window::default(), Instant::now());
        let passed: Vec<_> = (0..4).map(|_| window.pass(start, 2)).collect();
        assert_eq!(passed, [Pass::Yes, Pass::Yes, Pass::FirstRefusal, Pass::No]);
        assert_eq!(window.pass(start + WINDOW, 2), Pass::Yes);
    }
}
