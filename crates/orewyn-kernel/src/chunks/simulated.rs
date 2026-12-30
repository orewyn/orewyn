//! The chunks whose entities are simulated: `full` and in a footprint. The set is made once
//! for the footprints of a tick and follows the chunks that come and go, so that whether an
//! entity is simulated is one look at it
//! ([ADR-1641](../../../../docs/adr/ADR-1641-simulated-chunks-are-marked-once.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;
use crate::model::Section;

#[derive(Debug, Default)]
pub(super) struct Simulated {
    /// The revision of the footprints that the set was made from.
    revision: u64,
    footprint: BTreeSet<Section>,
    chunks: BTreeSet<ChunkPos>,
}

impl WorldChunks {
    /// Makes the set for the footprint of this world, unless the one of `revision` is there.
    pub(crate) fn mark_simulated(&mut self, revision: u64, footprint: Option<&BTreeSet<Section>>) {
        if self
            .simulated
            .as_ref()
            .is_some_and(|s| s.revision == revision)
        {
            return;
        }
        let footprint = footprint.cloned().unwrap_or_default();
        let chunks = self
            .entries
            .keys()
            .copied()
            .filter(|&pos| footprint.contains(&section_of(pos)) && self.full_entry(pos).is_some())
            .collect();
        self.simulated = Some(Simulated {
            revision,
            footprint,
            chunks,
        });
    }

    /// Whether the chunk is in the set; `None` if no set was made for `revision`.
    pub(crate) fn simulated(&self, pos: ChunkPos, revision: u64) -> Option<bool> {
        let set = self.simulated.as_ref().filter(|s| s.revision == revision)?;
        Some(set.chunks.contains(&pos))
    }

    /// Brings the set up to date for a chunk that changed or left.
    pub(super) fn note_simulated(&mut self, pos: ChunkPos) {
        let full = self.full_entry(pos).is_some();
        let Some(set) = &mut self.simulated else {
            return;
        };
        if full && set.footprint.contains(&section_of(pos)) {
            set.chunks.insert(pos);
        } else {
            set.chunks.remove(&pos);
        }
    }
}

/// The section of the footprints that holds a chunk.
fn section_of(pos: ChunkPos) -> Section {
    Section::of_block(f64::from(pos.x) * 16.0, f64::from(pos.z) * 16.0)
}
