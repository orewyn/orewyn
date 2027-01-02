//! The stack that functions run from, and the budget of commands that bounds all on it.

use std::sync::Arc;

use super::run::{Frame, Then};
use crate::kernel::commands::asked::Later;

/// What the stack holds.
#[derive(Debug)]
pub(crate) enum Item {
    Lines(Box<Frame>),
    /// What a plugin's command asked for, which runs where it comes up.
    Later(Box<Later>),
}

#[derive(Debug, Default)]
pub(crate) struct Runner {
    pub(super) stack: Vec<Item>,
    /// Calls of the command that runs, in the order they were made.
    pub added: Vec<Item>,
    pub(super) left: usize,
    pub most: usize,
    pub(super) calls: u32,
    pub halted: bool,
    /// Whether the command that runs returned from its function.
    pub returned: bool,
    /// Whether a condition's call returned something other than 0.
    pub passed: bool,
    /// Where the calls of a `return run` command answer.
    pub inherit: Option<(Then, Arc<str>, u32)>,
}

impl Runner {
    /// Takes `cost` of the budget; over it, everything stops.
    pub(super) fn take(&mut self, cost: usize) -> bool {
        if let Some(left) = self.left.checked_sub(cost) {
            self.left = left;
            return true;
        }
        if !self.halted {
            tracing::info!(
                target: "orewyn::console",
                "Command execution stopped due to limit (executed {} commands)",
                self.most
            );
        }
        self.halted = true;
        // What waits as `Later` ends its line or does nothing.
        self.stack.retain(|i| matches!(i, Item::Later(_)));
        self.added.retain(|i| matches!(i, Item::Later(_)));
        false
    }
}
