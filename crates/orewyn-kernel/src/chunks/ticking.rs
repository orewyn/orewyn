//! How many states that random ticks reach each section of a chunk holds, so that a tick
//! reads no palette to find the sections to pick from, as vanilla's count for each section
//! does.

use orewyn_shared::world::{Chunk, ChunkPos};

use super::world::WorldChunks;
use crate::kernel::ticks::Reach;

/// The counts of one chunk. It is made when random ticks first reach the chunk, kept right by
/// each block change, and dropped when the chunk is replaced.
#[derive(Debug)]
pub(super) struct Ticking {
    /// The states that were counted.
    stamp: u64,
    /// The counted states in each section, lowest first.
    sections: Box<[u16]>,
}

impl Ticking {
    fn of(chunk: &Chunk, reach: Reach<'_>) -> Self {
        let count = |blocks: &orewyn_shared::world::PalettedContainer| {
            u16::try_from(blocks.count(|s| reach.has(s))).unwrap_or(u16::MAX)
        };
        Self {
            stamp: reach.stamp,
            sections: chunk.sections.iter().map(|s| count(&s.blocks)).collect(),
        }
    }

    /// A block of `section` changed from the state `old` to `new`.
    pub(super) fn swap(&mut self, section: usize, old: u32, new: u32, reach: Reach<'_>) {
        // Counts of other states are made again before they are read.
        if let Some(count) = self.sections.get_mut(section) {
            *count = count
                .saturating_add(u16::from(reach.has(new)))
                .saturating_sub(u16::from(reach.has(old)));
        }
    }
}

impl WorldChunks {
    /// The counted states of each section of the `full` chunk at `pos`, with its lowest y.
    pub(crate) fn ticking_sections(&mut self, pos: ChunkPos) -> Option<(i32, &[u16])> {
        let reach = self.ticks.reach();
        let entry = self.entries.get_mut(&pos)?;
        let chunk = entry.chunk.as_ref()?;
        if chunk.status != orewyn_shared::world::Status::Full {
            return None;
        }
        if entry
            .ticking
            .as_ref()
            .is_none_or(|t| t.stamp != reach.stamp)
        {
            entry.ticking = Some(Ticking::of(chunk, reach));
        }
        let min_y = chunk.dimension.min_y;
        entry.ticking.as_ref().map(|t| (min_y, &*t.sections))
    }
}
