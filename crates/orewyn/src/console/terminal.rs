//! The terminal as it was before the editor: the editor's thread is still
//! reading, with the terminal in raw mode, when the instance stops.
//!
//! `ponytail:` elsewhere than Unix nothing is restored; the instance runs on
//! Unix. Upgrade path: save and set the Windows console mode here.

use std::io::Write as _;

#[cfg(unix)]
pub(super) struct Terminal(rustix::termios::Termios);

#[cfg(unix)]
impl Terminal {
    pub(super) fn save() -> Option<Self> {
        rustix::termios::tcgetattr(rustix::stdio::stdin())
            .ok()
            .map(Self)
    }

    fn restore(&self) {
        use rustix::termios::{OptionalActions, tcsetattr};
        // Nothing to do about a terminal that has gone.
        let _ = tcsetattr(rustix::stdio::stdin(), OptionalActions::Drain, &self.0);
    }
}

#[cfg(not(unix))]
pub(super) struct Terminal;

#[cfg(not(unix))]
impl Terminal {
    pub(super) fn save() -> Option<Self> {
        Some(Self)
    }

    fn restore(&self) {}
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // Clears the prompt that nobody reads any more.
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\r\x1b[K").and_then(|()| out.flush());
        self.restore();
    }
}
