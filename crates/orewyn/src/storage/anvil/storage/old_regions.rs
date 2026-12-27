//! Which region files of a world can hold old chunks, told without the lock of the world.
//!
//! A save holds that lock while it compresses and writes, and a generator asks for old chunks
//! for every chunk that it makes, so the threads that make chunks would wait for each save
//! ([ADR-0703](../../../../../../docs/adr/ADR-0703-old-chunk-reads-skip-new-regions.md)).

use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError, RwLock};

use orewyn_shared::world::ChunkPos;

use crate::storage::anvil::region::REGION_CHUNKS;

/// The regions that were there when the world was opened, and those that a save has put a
/// chunk with `blending_data` in since.
#[derive(Clone, Default)]
pub(super) struct OldRegions(Arc<RwLock<BTreeSet<(i32, i32)>>>);

impl OldRegions {
    pub(super) fn new(stored: Vec<(i32, i32)>) -> Self {
        Self(Arc::new(RwLock::new(stored.into_iter().collect())))
    }

    /// Whether the chunk at `pos` can be an old one.
    pub(super) fn may_hold(&self, pos: ChunkPos) -> bool {
        let regions = self.0.read().unwrap_or_else(PoisonError::into_inner);
        regions.contains(&region(pos))
    }

    /// Notes that an old chunk is about to be written at `pos`.
    pub(super) fn add(&self, pos: ChunkPos) {
        if !self.may_hold(pos) {
            let mut regions = self.0.write().unwrap_or_else(PoisonError::into_inner);
            regions.insert(region(pos));
        }
    }
}

fn region(pos: ChunkPos) -> (i32, i32) {
    (
        pos.x.div_euclid(REGION_CHUNKS),
        pos.z.div_euclid(REGION_CHUNKS),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_may_hold_old_chunks_from_the_open_or_from_a_save() {
        let regions = OldRegions::new(vec![(-1, 0)]);
        let at = |x, z| ChunkPos { x, z };
        assert!(regions.may_hold(at(-32, 31)));
        assert!(!regions.may_hold(at(0, 0)));
        regions.add(at(40, -1));
        assert!(regions.may_hold(at(63, -32)));
        assert!(!regions.may_hold(at(64, -1)));
    }
}
