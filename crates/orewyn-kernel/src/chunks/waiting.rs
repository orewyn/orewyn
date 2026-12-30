//! The chunks that wait to be lit as a whole, the one that has waited longest first. In position
//! order, a chunk at a high position could wait for as long as others came in below it.

use std::collections::{BTreeSet, VecDeque};

use orewyn_shared::world::ChunkPos;

#[derive(Debug, Default)]
pub(super) struct Waiting {
    order: VecDeque<ChunkPos>,
    queued: BTreeSet<ChunkPos>,
}

impl Waiting {
    /// Adds a chunk at the back. One that waits already keeps its place.
    pub(super) fn insert(&mut self, pos: ChunkPos) {
        if self.queued.insert(pos) {
            self.order.push_back(pos);
        }
    }

    pub(super) fn pop(&mut self) -> Option<ChunkPos> {
        let pos = self.order.pop_front()?;
        self.queued.remove(&pos);
        Some(pos)
    }

    pub(super) fn contains(&self, pos: ChunkPos) -> bool {
        self.queued.contains(&pos)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.order.clear();
        self.queued.clear();
    }
}
