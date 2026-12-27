//! When a simulated player does what the script tells it
//! ([ADR-0721](../../../../../docs/adr/ADR-0721-the-harness-runs-in-lockstep.md)).

use tokio::sync::mpsc;

use crate::tools::harness::client::Command;
use crate::tools::harness::clock::Grid;

/// Reads of nothing after which a player acts without its mark. A full queue drops marks,
/// and a loop that holds sends no other.
const QUIET: u32 = 100;

/// The action that a player is to do, once it has seen what was before its step.
#[derive(Default)]
pub struct Scripted {
    next: Option<Command>,
    quiet: u32,
}

impl Scripted {
    /// Notes whether a read gave something.
    pub const fn heard(&mut self, something: bool) {
        self.quiet = if something { 0 } else { self.quiet + 1 };
    }

    /// The action to do now. The player has the mark of the last tick before its step, so
    /// what it acts on, such as a menu, has arrived.
    pub fn due(
        &mut self,
        commands: &mut mpsc::UnboundedReceiver<Command>,
        grid: Option<&Grid>,
        over: u64,
    ) -> Option<Command> {
        if self.next.is_none() {
            self.next = commands.try_recv().ok();
            self.quiet = 0;
        }
        let step = self.next.as_ref()?.0;
        let seen = grid.is_some_and(|g| over >= g.before(step));
        self.next.take_if(|_| seen || self.quiet >= QUIET)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::harness::scenario::Action;

    #[test]
    fn a_player_acts_once_it_has_the_mark_before_its_step() {
        #[expect(
            clippy::disallowed_methods,
            reason = "a test sends a fixed number of actions"
        )]
        let (tx, mut rx) = mpsc::unbounded_channel();
        let grid = Grid::new(20, 4);
        assert!(tx.send((2, Action::Swing)).is_ok());
        let mut script = Scripted::default();
        assert!(
            script
                .due(&mut rx, Some(&grid), grid.before(2) - 1)
                .is_none()
        );
        let done = script.due(&mut rx, Some(&grid), grid.before(2));
        assert!(matches!(done, Some((2, Action::Swing))));
    }
}
