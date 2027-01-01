//! Which blocks random ticks reach in each section of a chunk, so that a tick reads no palette
//! to find the sections to pick from, as vanilla's count for each section does, and no block
//! for a pick that no random tick reaches. Reading one is several steps through memory, and a
//! tick picks thousands ([ADR-3284](../../../../docs/adr/ADR-3284-random-picks-test-a-bit-before-they-read-a-block.md)).

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{Chunk, ChunkPos, PalettedContainer, block_index};

use super::world::WorldChunks;
use crate::kernel::ticks::Reach;

/// A bit for each block of a section, by [`block_index`].
type Bits = [u64; 64];

/// The index of the block at a position in its section.
fn index_in_section(min_y: i32, [x, y, z]: Pos) -> usize {
    let low = |v: i32| usize::try_from(v & 15).unwrap_or(0);
    block_index(low(x), low(y.wrapping_sub(min_y)), low(z))
}

fn put(bits: &mut Bits, index: usize, reached: bool) {
    if let Some(word) = bits.get_mut(index / 64) {
        let bit = 1 << (index % 64);
        *word = if reached { *word | bit } else { *word & !bit };
    }
}

/// The reached blocks of one section. `None` while it has none.
fn reached_in(blocks: &PalettedContainer, reach: Reach<'_>) -> Option<Box<Bits>> {
    // The palette answers without reading the blocks.
    if !blocks.may_hold(|s| reach.has(s)) {
        return None;
    }
    let mut bits = Box::new([0; 64]);
    for (index, state) in blocks.values().into_iter().enumerate() {
        put(&mut bits, index, reach.has(state));
    }
    Some(bits)
}

/// The reached blocks of one chunk. It is made when random ticks first reach the chunk, kept
/// right by each block change, and dropped when the chunk is replaced.
#[derive(Debug)]
pub(super) struct Ticking {
    /// The states that were counted.
    stamp: u64,
    /// The number of reached blocks in each section, lowest first.
    sections: Box<[u16]>,
    /// Which they are.
    blocks: Box<[Option<Box<Bits>>]>,
}

impl Ticking {
    fn of(chunk: &Chunk, reach: Reach<'_>) -> Self {
        let blocks: Box<[_]> = chunk
            .sections
            .iter()
            .map(|s| reached_in(&s.blocks, reach))
            .collect();
        let count = |bits: &Option<Box<Bits>>| {
            let ones = bits.iter().flat_map(|b| b.iter()).map(|w| w.count_ones());
            u16::try_from(ones.sum::<u32>()).unwrap_or(u16::MAX)
        };
        Self {
            stamp: reach.stamp,
            sections: blocks.iter().map(count).collect(),
            blocks,
        }
    }

    /// The block at `pos` changed from the state `old` to `new`.
    pub(super) fn swap(&mut self, min_y: i32, pos: Pos, old: u32, new: u32, reach: Reach<'_>) {
        let Ok(section) = usize::try_from((pos[1] - min_y) >> 4) else {
            return;
        };
        // Counts of other states are made again before they are read.
        if let Some(count) = self.sections.get_mut(section) {
            *count = count
                .saturating_add(u16::from(reach.has(new)))
                .saturating_sub(u16::from(reach.has(old)));
        }
        if let Some(bits) = self.blocks.get_mut(section) {
            if bits.is_none() && reach.has(new) {
                *bits = Some(Box::new([0; 64]));
            }
            if let Some(bits) = bits {
                put(bits, index_in_section(min_y, pos), reach.has(new));
            }
        }
    }

    /// Whether random ticks reach the block at `pos`.
    fn reaches(&self, min_y: i32, pos: Pos) -> bool {
        let section = usize::try_from((pos[1] - min_y) >> 4).ok();
        let bits = section.and_then(|s| self.blocks.get(s)?.as_deref());
        let index = index_in_section(min_y, pos);
        bits.and_then(|b| b.get(index / 64))
            .is_some_and(|word| word & (1 << (index % 64)) != 0)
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

    /// The first of `picks`, all in the chunk at `pos`, whose block random ticks may reach, as
    /// the blocks are now. After a write that replaced the chunk's blocks that is each pick.
    pub(crate) fn first_reached(&self, pos: ChunkPos, picks: &[Pos]) -> Option<usize> {
        let entry = self.entries.get(&pos)?;
        let stamp = self.ticks.reach().stamp;
        let (Some(ticking), Some(chunk)) = (&entry.ticking, &entry.chunk) else {
            return (!picks.is_empty()).then_some(0);
        };
        if ticking.stamp != stamp {
            return (!picks.is_empty()).then_some(0);
        }
        let min_y = chunk.dimension.min_y;
        picks.iter().position(|&at| ticking.reaches(min_y, at))
    }
}
