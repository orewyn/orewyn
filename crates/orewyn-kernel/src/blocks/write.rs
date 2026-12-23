//! The one path that changes blocks: players, plugins and neighbour updates all go through it.

use std::collections::BTreeMap;

use orewyn_world::behaviour::{BlockView, Pos};

use super::neighbors::{NeighbourQueue, Update};
use crate::chunks::WorldChunks;

/// The changes of one tick in one world, waiting to be sent: the latest state of each block.
pub(crate) type Changed = BTreeMap<Pos, u32>;

/// Writes blocks of one world.
pub(crate) struct Editor<'a> {
    pub chunks: &'a mut WorldChunks,
    pub changed: &'a mut Changed,
}

impl Editor<'_> {
    /// Sets a block. With `updates`, its neighbours react as in vanilla. Returns false where
    /// the position is not in a loaded chunk.
    pub(crate) fn set(&mut self, pos: Pos, state: u32, updates: bool) -> bool {
        let mut queue = NeighbourQueue::default();
        if !self.change(pos, state, updates.then_some(&mut queue)) {
            return false;
        }
        let dropped = queue.run(|u, q| self.update(u, q));
        if dropped > 0 {
            tracing::error!(?pos, dropped, "a chain of neighbour updates was cut");
        }
        true
    }

    fn change(&mut self, pos: Pos, state: u32, queue: Option<&mut NeighbourQueue>) -> bool {
        let Some(old) = self.chunks.set_block(pos, state) else {
            return false;
        };
        if old != state {
            self.changed.insert(pos, state);
            if let Some(q) = queue {
                q.changed(pos);
            }
            self.chunks.tick_after_update(pos);
            // Vanilla's flags for these: no neighbour is told.
            for (at, portal) in crate::portals::light::lit(self.chunks, pos) {
                self.change(at, portal, None);
            }
        }
        true
    }

    fn update(&mut self, update: Update, queue: &mut NeighbourQueue) {
        let (pos, next) = match update {
            Update::Neighbour { pos, source } => {
                let Some(state) = self.chunks.state(pos) else {
                    return;
                };
                let next = self
                    .chunks
                    .behaviour(state)
                    .and_then(|b| b.neighbour_changed(&*self.chunks, pos, state, source));
                (pos, next)
            }
            Update::Shape { pos, side } => {
                let (Some(state), Some(other)) =
                    (self.chunks.state(pos), self.chunks.state(side.from(pos)))
                else {
                    return;
                };
                let next = self
                    .chunks
                    .behaviour(state)
                    .map(|b| b.update_shape(&*self.chunks, pos, state, side, other))
                    .filter(|n| *n != state);
                (pos, next.map(|n| self.left_behind(state, n)))
            }
        };
        if let Some(next) = next {
            self.change(pos, next, Some(queue));
        }
        if let Update::Neighbour { pos, .. } = update {
            self.chunks.tick_after_update(pos);
        }
    }

    /// What is left when the block of `old` breaks into `new`: a block in water leaves water.
    pub(crate) fn left_behind(&self, old: u32, new: u32) -> u32 {
        let water = self.chunks.water();
        let air = self.chunks.air();
        let wet = self.chunks.traits(old).is_some_and(|t| t.fluid);
        match water {
            Some(water) if new == air && wet && !self.chunks.is_water(old) => water,
            _ => new,
        }
    }
}
