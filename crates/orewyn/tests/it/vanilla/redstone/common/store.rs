//! Block states in 16 by 16 by 16 sections, as a kernel keeps them.

use std::cell::Cell;
use std::collections::BTreeMap;

use orewyn_shared::world::{BlockPos, block_index};

/// The states of a world; air where nothing was written.
#[derive(Default)]
pub(super) struct Store {
    slots: BTreeMap<u64, usize>,
    sections: Vec<Box<[u32; 4096]>>,
    /// The section of the last read, which the next one mostly hits.
    last: Cell<Option<(u64, usize)>>,
}

/// The section of a position as one number, and the index inside it. The world of the tests is
/// far smaller than the 2^21 sections that fit on each axis.
fn key(pos: BlockPos) -> (u64, usize) {
    let part = |v: i32| u64::from((v >> 4).cast_unsigned() & 0x1f_ffff);
    let section = part(pos.x) << 42 | part(pos.y) << 21 | part(pos.z);
    let low = |v: i32| usize::try_from(v & 15).unwrap();
    (section, block_index(low(pos.x), low(pos.y), low(pos.z)))
}

impl Store {
    fn slot(&self, section: u64) -> Option<usize> {
        if let Some((last, slot)) = self.last.get()
            && last == section
        {
            return Some(slot);
        }
        let slot = *self.slots.get(&section)?;
        self.last.set(Some((section, slot)));
        Some(slot)
    }

    pub(super) fn get(&self, pos: BlockPos) -> u32 {
        let (section, index) = key(pos);
        self.slot(section).map_or(0, |s| self.sections[s][index])
    }

    pub(super) fn set(&mut self, pos: BlockPos, state: u32) {
        let (section, index) = key(pos);
        let slot = self.slot(section).unwrap_or_else(|| {
            self.sections.push(Box::new([0; 4096]));
            self.slots.insert(section, self.sections.len() - 1);
            self.sections.len() - 1
        });
        self.sections[slot][index] = state;
    }
}
