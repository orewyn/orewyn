//! The chunks whose entities are simulated: `full` and in a footprint. The set follows what
//! changes, the footprints and the chunks that come and go, so that whether an entity is
//! simulated is one look at it
//! ([ADR-3899](../../../../docs/adr/ADR-3899-the-simulated-chunks-follow-what-changed.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;
use crate::model::Section;

/// Chunks along a side of a section.
const SECTION_CHUNKS: i32 = 8;

#[derive(Debug, Default)]
pub(super) struct Simulated {
    /// The revision of the footprints that the set follows.
    revision: u64,
    footprint: BTreeSet<Section>,
    chunks: BTreeSet<ChunkPos>,
}

impl WorldChunks {
    /// Brings the set to the footprint of this world, unless it follows `revision` already.
    /// The first set looks at every chunk in memory; after it, only the chunks of the
    /// sections that left or came.
    pub(crate) fn mark_simulated(&mut self, revision: u64, footprint: Option<&BTreeSet<Section>>) {
        if self
            .simulated
            .as_ref()
            .is_some_and(|s| s.revision == revision)
        {
            return;
        }
        let none = BTreeSet::new();
        let footprint = footprint.unwrap_or(&none);
        let mut set = match self.simulated.take() {
            Some(set) => self.moved(set, footprint),
            None => self.whole(footprint),
        };
        set.revision = revision;
        set.footprint.clone_from(footprint);
        self.simulated = Some(set);
    }

    /// The set for `footprint`, from every chunk in memory.
    fn whole(&self, footprint: &BTreeSet<Section>) -> Simulated {
        let loaded = self.entries.keys().copied();
        let chunks = loaded
            .filter(|&pos| footprint.contains(&section_of(pos)) && self.full_entry(pos).is_some())
            .collect();
        Simulated {
            chunks,
            ..Simulated::default()
        }
    }

    /// `set`, whose chunks are those of its footprint, with the chunks of `footprint`.
    fn moved(&self, mut set: Simulated, footprint: &BTreeSet<Section>) -> Simulated {
        for &left in set.footprint.difference(footprint) {
            for pos in chunks_of(left) {
                set.chunks.remove(&pos);
            }
        }
        for &came in footprint.difference(&set.footprint) {
            let full = chunks_of(came).filter(|&pos| self.full_entry(pos).is_some());
            set.chunks.extend(full);
        }
        set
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

/// The chunks of a section of the footprints.
fn chunks_of(section: Section) -> impl Iterator<Item = ChunkPos> {
    let side = |at: i32| {
        let first = at.saturating_mul(SECTION_CHUNKS);
        first..first.saturating_add(SECTION_CHUNKS)
    };
    side(section.x).flat_map(move |x| side(section.z).map(move |z| ChunkPos { x, z }))
}
