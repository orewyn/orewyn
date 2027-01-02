//! What `benches/changed.rs` measures: the blocks of a large edit, from the first write of the
//! tick to what each chunk's message holds.

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::Pos;

use super::changed::Changed;
use super::flush::by_chunk;

/// The writes of one edit: distinct blocks in 16 chunks, in no order.
#[derive(Debug)]
pub struct Edit {
    writes: Vec<(Pos, u32)>,
}

impl Edit {
    /// `count` writes, at most 65536.
    #[must_use]
    pub fn new(count: u32) -> Self {
        let writes = (0..count.min(1 << 16)).map(|i| {
            // An odd factor visits every number below 65536 once.
            let at = i.wrapping_mul(40_503) & 0xffff;
            let part = |shift: u32| i32::from(u8::try_from((at >> shift) & 15).unwrap_or(0));
            let x = part(0) + 16 * (part(12) & 3);
            let z = part(4) + 16 * (part(12) >> 2);
            ([x, 64 + part(8), z], i)
        });
        Self {
            writes: writes.collect(),
        }
    }

    /// Writes the edit and collects it by chunk. Returns how many blocks the messages hold.
    #[must_use]
    pub fn collect(&self) -> usize {
        let mut changed = Changed::default();
        for &(pos, state) in &self.writes {
            changed.blocks.insert(pos, state);
        }
        let chunks = by_chunk(changed.blocks, BTreeSet::new(), &[]);
        chunks.values().map(|delta| delta.blocks.len()).sum()
    }
}
