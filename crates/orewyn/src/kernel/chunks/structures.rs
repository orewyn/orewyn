//! The structures of the loaded chunks, for the spawn cycle.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::spawning::{ChunkBounds, StructureBounds};

use super::world::WorldChunks;

/// What has been read of the structures of a world, by chunk.
///
/// `ponytail:` an entry stays when its chunk unloads, so that a far start of a fortress is
/// still known; it grows with the explored area. A start whose chunk no player ever had
/// loaded since the instance started is unknown; a chunk ticket for it would fix that.
#[derive(Debug, Default)]
pub(crate) struct Structures(BTreeMap<ChunkPos, ChunkBounds>);

impl WorldChunks {
    /// Reads the structures of `chunks` and of the chunks whose starts reach them, as far as
    /// they are loaded and not read yet.
    pub(crate) fn index_structures(&mut self, chunks: &[ChunkPos]) {
        let starts: Vec<ChunkPos> = chunks
            .iter()
            .flat_map(|&pos| {
                self.index_chunk(pos);
                let read = self.structures.0.get(&pos);
                read.into_iter()
                    .flat_map(|s| s.references.iter().flat_map(|(_, at)| at.iter().copied()))
                    .collect::<Vec<_>>()
            })
            .collect();
        for pos in starts {
            self.index_chunk(pos);
        }
    }

    fn index_chunk(&mut self, pos: ChunkPos) {
        if self.structures.0.contains_key(&pos) {
            return;
        }
        let Some(spawning) = &self.providers.spawning else {
            return;
        };
        let Some(chunk) = self.full(pos).filter(|c| !c.opaque.is_empty()) else {
            return;
        };
        let read = spawning.structures(&chunk.opaque);
        self.structures.0.insert(pos, read);
    }

    /// The starts that reach `chunk`, of those that have been read.
    pub(super) fn starts_at(&self, chunk: ChunkPos) -> Vec<Arc<StructureBounds>> {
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
