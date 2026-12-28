//! What the blocks of one world wait for the plugins with.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::{Cause, Change};

use super::react::Watched;
use super::write::Editor;
use crate::kernel::events::wire::BlockChange;

/// The changes that do not come from a reaction of a tick.
#[derive(Debug, Default)]
pub(crate) struct HeldBack {
    /// Which block events have a plugin that watches them, as of the start of the tick.
    pub(crate) watched: Watched,
    /// Blocks that would form and piston moves, raised at the start of the next tick.
    pub(crate) changes: Vec<BlockChange>,
}

impl BlockChange {
    /// What plugins decide on for `change`, whose first block is `was`.
    pub(super) fn of(change: Change, was: u32) -> Self {
        Self {
            from: change.from,
            blocks: change.blocks,
            was,
            cause: change.cause,
            owner: None,
        }
    }
}

impl Editor<'_> {
    /// Whether turning the block at `pos` into `next` waits for the plugins: it is a block
    /// that forms, and a plugin watches that.
    pub(super) fn holds_back(&mut self, pos: Pos, next: u32) -> bool {
        let was = self.chunks.state(pos);
        was.is_some_and(|was| self.hold_form(pos, was, next))
    }

    /// Makes the change of a plugin's block for `cause`: true if it is set now, false if it
    /// waits for the plugins that watch its event, like [`super::react::Reactor`] does.
    pub(crate) fn caused(&mut self, from: Pos, cause: Cause, blocks: Vec<(Pos, u32)>) -> bool {
        let change = Change {
            cause,
            from,
            blocks,
        };
        if !self.chunks.live.held.watched.watches(cause) {
            self.apply_all(change);
            return true;
        }
        let first = change.blocks.first();
        if let Some(was) = first.and_then(|&(to, _)| self.chunks.state(to)) {
            self.chunks
                .live
                .held
                .changes
                .push(BlockChange::of(change, was));
        }
        false
    }

    /// What to set at `pos` for a block that falls or is moved there as `coming` and would
    /// arrive as `next`: it stays `coming` while the plugins decide on the block that forms.
    pub(crate) fn arriving(&mut self, pos: Pos, coming: u32, next: u32) -> u32 {
        if self.hold_form(pos, coming, next) {
            coming
        } else {
            next
        }
    }

    /// Holds `next` back if `old` forms it and a plugin watches that.
    fn hold_form(&mut self, pos: Pos, old: u32, next: u32) -> bool {
        if !self.chunks.live.held.watched.watches(Cause::Form) {
            return false;
        }
        let provider = self.chunks.behaviour(next);
        if !provider.is_some_and(|b| b.forms(old, next)) {
            return false;
        }
        // Each update of a neighbour asks again, and the last one is what counts.
        let held = &mut self.chunks.live.held.changes;
        held.retain(|c| {
            let first = c.blocks.first().map(|b| b.0);
            c.cause != Cause::Form || c.from != pos || first != Some(pos)
        });
        held.push(BlockChange {
            from: pos,
            blocks: vec![(pos, next)],
            was: old,
            cause: Cause::Form,
            owner: None,
        });
        true
    }
}
