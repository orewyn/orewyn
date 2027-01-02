//! The chunks that hold an entity and are not loaded: they load for it, so that it is saved
//! with them
//! ([ADR-0465](../../../../docs/adr/ADR-0465-entities-load-the-chunk-they-are-in.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;

use super::plan;
use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

/// The ticks between two looks for entities in chunks that are not loaded.
const LOOK_EVERY: u64 = 20;
/// The most chunks of one world that load for their entities at a time, so that a plugin
/// that scatters entities does not fill the queue of the generator.
///
/// `ponytail:` a chunk that a broken neighbour keeps from `full` holds its place in the
/// count. Upgrade path: give up on a chunk that has no step left to take.
const MAX_LOADING: usize = 16;

impl WorldChunks {
    /// Whether this tick looks for them.
    pub(crate) fn looks_for_strays(&self) -> bool {
        self.keeps_generated() && self.tick.is_multiple_of(LOOK_EVERY)
    }

    /// Loads the chunks of `entities`, one position for each chunk that has some, and lets go
    /// of those that are loaded now or have lost theirs: they leave after the unload delay.
    pub(crate) fn hold_strays(&mut self, entities: impl Iterator<Item = ChunkPos>) {
        let wanted: BTreeSet<ChunkPos> = entities.filter(|p| self.full(*p).is_none()).collect();
        let done: Vec<ChunkPos> = self.kept.strays.difference(&wanted).copied().collect();
        for pos in done {
            self.kept.strays.remove(&pos);
            self.unpin(pos);
        }
        let held = self.kept.strays.iter();
        let mut loading = held
            .filter(|p| !self.failed(**p) && !self.stuck.contains(p))
            .count();
        for pos in wanted {
            if loading >= MAX_LOADING {
                break;
            }
            if self.kept.strays.insert(pos) {
                self.pin(pos);
                loading += 1;
            }
        }
    }

    /// Loads all of them before it returns, for a save that cannot wait for later ticks.
    pub(crate) fn load_strays(&mut self, pool: &Pool, entities: impl Iterator<Item = ChunkPos>) {
        if !self.keeps_generated() {
            return;
        }
        let wanted: Vec<ChunkPos> = entities.filter(|p| self.full(*p).is_none()).collect();
        if wanted.is_empty() {
            return;
        }
        for &pos in &wanted {
            self.pin(pos);
        }
        self.settle(pool, &wanted);
        for pos in wanted {
            self.unpin(pos);
        }
    }

    /// Loads one chunk before it returns, as far as it can get, for what a joining player
    /// brings with it.
    pub(crate) fn load_at_once(&mut self, pool: &Pool, pos: ChunkPos) {
        if self.full(pos).is_none() {
            self.pin(pos);
            self.settle(pool, &[pos]);
            self.unpin(pos);
        }
    }

    /// Takes chunks to `full` before it returns, as far as they can get there.
    pub(super) fn settle(&mut self, pool: &Pool, wanted: &[ChunkPos]) {
        let needs = plan::required(&self.pipeline, wanted.iter().copied());
        let asked: Vec<ChunkPos> = needs.keys().copied().collect();
        self.load_now(pool, &asked);
        // A step that is out for one of them is dropped when it comes in.
        while self.advance_now(pool, Some(&needs)) {}
    }
}
