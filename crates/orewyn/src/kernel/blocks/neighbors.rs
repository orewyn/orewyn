//! The queue of neighbour updates, in vanilla's order (`CollectingNeighborUpdater`).
//!
//! A change of a block queues updates of its neighbours. An update that causes further changes
//! queues more, and those run before the remaining updates of the change before it: depth first,
//! and in the order that they were queued within one change. A chain that runs longer than
//! [`MAX_CHAIN`] is cut, as vanilla's `max-chained-neighbor-updates` does. Fluids (0.2.3) and
//! redstone (0.4.x) queue their updates here too.

use orewyn_shared::world::behaviour::{Pos, Side};

/// Vanilla's default for `max-chained-neighbor-updates`.
pub const MAX_CHAIN: u32 = 1_000_000;

/// One update that waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// Vanilla's `neighborChanged`: the block at `pos` is told that `source` changed.
    Neighbour {
        /// Who is told.
        pos: Pos,
        /// What changed.
        source: Pos,
    },
    /// Vanilla's `updateShape`: the block at `pos` is told that the block on `side` changed.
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
    stack: Vec<Update>,
    added: Vec<Update>,
    count: u32,
}

impl NeighbourQueue {
    /// Queues an update.
    pub fn push(&mut self, update: Update) {
        self.added.push(update);
    }

    /// Queues the updates that a change of the block at `pos` causes: each neighbour is told in
    /// vanilla's neighbour order, then each gets a shape update in vanilla's shape order.
    pub fn changed(&mut self, pos: Pos) {
        for side in Side::NEIGHBOUR_ORDER {
            self.push(Update::Neighbour {
                pos: side.from(pos),
                source: pos,
            });
        }
        for side in Side::SHAPE_ORDER {
            self.push(Update::Shape {
                pos: side.from(pos),
                side: side.opposite(),
            });
        }
    }

    /// Runs every update with `run`, which may queue more. Returns how many were dropped
    /// because the chain was too long.
    pub fn run(&mut self, mut run: impl FnMut(Update, &mut Self)) -> usize {
        loop {
            while let Some(u) = self.added.pop() {
                self.stack.push(u);
            }
            let Some(next) = self.stack.pop() else {
                break;
            };
            if self.count >= MAX_CHAIN {
                let dropped = self.stack.len() + 1;
                self.stack.clear();
                self.count = 0;
                return dropped;
            }
            self.count += 1;
            run(next, self);
        }
        self.count = 0;
        0
    }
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
        };
        let mut queue = NeighbourQueue::default();
        queue.push(at(1));
        queue.push(at(2));
        let mut seen = Vec::new();
        queue.run(|u, q| {
            seen.push(u);
            if u == at(1) {
                q.push(at(3));
                q.push(at(4));
            }
        });
        assert_eq!(seen, [at(1), at(3), at(4), at(2)]);
    }
}
