//! The structures of the loaded chunks, for the spawn cycle and advancements.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::spawning::{ChunkBounds, StructureBounds};

use super::world::WorldChunks;

/// The most chunks of one world that load for their structure starts at a time.
///
/// `ponytail:` a start chunk that a broken neighbour keeps from `full` holds its place, as a
/// stray does. Upgrade path: give up on a chunk that has no step left to take.
const MAX_LOADING: usize = 16;

/// What has been read of the structures of a world, by chunk.
///
/// `ponytail:` an entry stays when its chunk unloads, so that a far start of a fortress is
/// still known; it grows with the explored area.
#[derive(Debug, Default)]
pub(crate) struct Structures(BTreeMap<ChunkPos, ChunkBounds>);

impl WorldChunks {
    /// Reads the structures of `chunks`, and of the chunks whose starts reach them. A start
    /// chunk that is not in memory loads for it
    /// ([ADR-0705](../../../../docs/adr/ADR-0705-structure-starts-load-for-the-spawn-cycle.md)).
    ///
    /// Takes out of `chunks` those of which a start is still to come, so that the mobs of the
    /// biome do not spawn in a structure. `wanted` says which structures matter.
    pub(crate) fn index_structures(
        &mut self,
        chunks: &mut Vec<ChunkPos>,
        wanted: impl Fn(&str) -> bool,
    ) {
        for &pos in chunks.iter() {
            self.index_chunk(pos);
        }
        let mut missing = BTreeSet::new();
        chunks.retain(|pos| {
            let Some(here) = self.structures.0.get(pos) else {
                return true;
            };
            let mut known = true;
            for (_, starts) in here.references.iter().filter(|(id, _)| wanted(id)) {
                for at in starts {
                    if !self.structures.0.contains_key(at) && !self.lost(*at) {
                        missing.insert(*at);
                        known = false;
                    }
                }
            }
            known
        });
        for pos in missing {
            self.index_chunk(pos);
            if !self.structures.0.contains_key(&pos)
                && self.kept.starts.len() < MAX_LOADING
                && self.kept.starts.insert(pos)
            {
                self.pin(pos);
            }
        }
    }

    /// Reads the start chunks that have loaded, and lets go of them: they leave after the
    /// unload delay.
    pub(crate) fn read_loaded_starts(&mut self) {
        let mut done = Vec::new();
        for pos in self.kept.starts.clone() {
            self.index_chunk(pos);
            if self.structures.0.contains_key(&pos) || self.lost(pos) {
                done.push(pos);
            }
        }
        for pos in done {
            self.kept.starts.remove(&pos);
            self.unpin(pos);
        }
    }

    /// Whether a chunk will not come: it did not load, or a step of it keeps failing.
    fn lost(&self, pos: ChunkPos) -> bool {
        self.failed(pos) || self.stuck.contains(&pos)
    }

    fn index_chunk(&mut self, pos: ChunkPos) {
        if self.structures.0.contains_key(&pos) {
            return;
        }
        let Some(spawning) = &self.providers.spawning else {
            return;
        };
        // With no generator, a chunk that is stored unfinished stays so.
        let chunk = if self.providers.generator.is_some() {
            self.full(pos)
        } else {
            self.get(pos)
        };
        let Some(chunk) = chunk else {
            return;
        };
        // A chunk that was loaded for its start and has no data has none to wait for.
        if chunk.opaque.is_empty() && !self.kept.starts.contains(&pos) {
            return;
        }
        let read = spawning.structures(&chunk.opaque);
        self.structures.0.insert(pos, read);
    }

    /// The starts that reach `chunk`, of those that have been read.
    pub(crate) fn starts_at(&self, chunk: ChunkPos) -> Vec<Arc<StructureBounds>> {
        let Some(here) = self.structures.0.get(&chunk) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (id, chunks) in &here.references {
            for at in chunks {
                let starts = self.structures.0.get(at).map(|s| s.starts.iter());
                found.extend(
                    starts
                        .into_iter()
                        .flatten()
                        .filter(|s| &s.id == id)
                        .cloned(),
                );
            }
        }
        found
    }
}
