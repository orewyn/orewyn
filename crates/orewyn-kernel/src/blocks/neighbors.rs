//! The queue of neighbour updates, in vanilla's order (`CollectingNeighborUpdater`).
//!
//! A change of a block queues updates of its neighbours. An update that causes further changes
//! queues more, and those run before the remaining updates of the change before it: depth first,
//! and in the order that they were queued within one change. A chain that runs longer than
//! the config's `worlds.max-chained-neighbor-updates` is cut, as vanilla's property of that
//! name does. Fluids (0.2.3) and redstone queue their updates here too. As in vanilla, an update that is queued while no chain
//! runs starts one at once.

use orewyn_shared::world::behaviour::{Pos, Side};

/// One update that waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// The block at `pos` is told that `source` changed.
    Neighbour {
        /// Who is told.
        pos: Pos,
        /// What changed.
        source: Pos,
        /// The index in the block registry of the block that changed.
        block: u32,
    },
    /// The block at `pos` is told that the block on `side` changed.
    Shape {
        /// Who is told.
        pos: Pos,
        /// Where the change is, seen from `pos`.
        side: Side,
    },
}

/// The updates that wait, and those queued by the update that runs now.
#[derive(Debug, Default)]
pub struct NeighbourQueue {
    /// Most updates of one chain; 0 for no limit.
    limit: u32,
    stack: Vec<Update>,
    added: Vec<Update>,
    count: u32,
    running: bool,
    dropped: usize,
}

impl NeighbourQueue {
    /// A queue that cuts a chain after `limit` updates; 0 never cuts.
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// Queues an update.
    pub fn push(&mut self, update: Update) {
        self.added.push(update);
    }

    /// Takes over the run of the chain. False when it runs already, further up the call.
    pub fn start(&mut self) -> bool {
        !std::mem::replace(&mut self.running, true)
    }

    /// Whether a chain runs or is stopped before its end.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// The next update to run, or `None` when the chain ends.
    pub fn take(&mut self) -> Option<Update> {
        while let Some(u) = self.added.pop() {
            self.stack.push(u);
        }
        let next = self.stack.pop();
        if next.is_some() && self.limit > 0 && self.count >= self.limit {
            self.dropped = self.stack.len() + 1;
            self.stack.clear();
            self.count = 0;
            return None;
        }
        self.count = self.count.saturating_add(u32::from(next.is_some()));
        next
    }

    /// Ends the run that [`Self::start`] took. Returns how many updates were dropped because
    /// the chain was too long.
    pub fn finish(&mut self) -> usize {
        self.running = false;
        self.count = 0;
        std::mem::take(&mut self.dropped)
    }
}

/// The updates that a change of the block at `pos` causes for its neighbours, in vanilla's
/// neighbour order. `block` is the registry index of the block that changed.
pub fn neighbours(pos: Pos, block: u32) -> impl Iterator<Item = Update> {
    Side::NEIGHBOUR_ORDER
        .into_iter()
        .map(move |side| Update::Neighbour {
            pos: side.from(pos),
            source: pos,
            block,
        })
}

/// The shape updates around a change at `pos`, in vanilla's shape order.
pub fn shapes(pos: Pos) -> impl Iterator<Item = Update> {
    Side::SHAPE_ORDER
        .into_iter()
        .map(move |side| Update::Shape {
            pos: side.from(pos),
            side: side.opposite(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Updates run depth first, and in the order queued within one change.
    #[test]
    fn updates_of_a_change_run_before_the_rest() {
        let at = |x| Update::Neighbour {
            pos: [x, 0, 0],
            source: [0, 0, 0],
            block: 0,
        };
        let mut queue = NeighbourQueue::default();
        queue.push(at(1));
        queue.push(at(2));
        let mut seen = Vec::new();
        assert!(queue.start());
        while let Some(u) = queue.take() {
            assert!(!queue.start(), "a chain that runs is not started again");
            seen.push(u);
            if u == at(1) {
                queue.push(at(3));
                queue.push(at(4));
            }
        }
        assert_eq!(queue.finish(), 0);
        assert_eq!(seen, [at(1), at(3), at(4), at(2)]);
    }
}
