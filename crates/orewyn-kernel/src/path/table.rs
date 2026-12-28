//! A reusable map from block positions to `u32`, with no hash seed and a
//! constant-time clear.

use orewyn_shared::world::BlockPos;

/// A position as one word, in vanilla's packed layout of a block position.
#[allow(
    clippy::cast_sign_loss,
    reason = "the bits are the point; each field is masked"
)]
pub(super) fn pack(pos: BlockPos) -> u64 {
    let field = |v: i32, bits: u32| u64::from(v as u32) & ((1 << bits) - 1);
    (field(pos.x, 26) << 38) | (field(pos.z, 26) << 12) | field(pos.y, 12)
}

#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    key: u64,
    value: u32,
    generation: u32,
}

/// Open addressing with linear probing; grows at half full.
#[derive(Debug, Default)]
pub(super) struct PosMap {
    slots: Vec<Slot>,
    generation: u32,
    len: usize,
}

impl PosMap {
    pub(super) fn clear(&mut self) {
        self.len = 0;
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 || self.slots.is_empty() {
            self.generation = 1;
            self.slots.clear();
            self.slots.resize(256, Slot::default());
        }
    }

    /// The slot that holds `key`, or the free slot where it belongs.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the hash is masked to the table size"
    )]
    fn find(&self, key: u64) -> usize {
        let mask = self.slots.len() - 1;
        let mut i = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize & mask;
        while self.slots[i].generation == self.generation && self.slots[i].key != key {
            i = (i + 1) & mask;
        }
        i
    }

    pub(super) fn get(&self, key: u64) -> Option<u32> {
        let slot = self.slots[self.find(key)];
        (slot.generation == self.generation).then_some(slot.value)
    }

    /// Adds a key that is not in the map.
    pub(super) fn insert(&mut self, key: u64, value: u32) {
        if (self.len + 1) * 2 > self.slots.len() {
            self.grow();
        }
        let i = self.find(key);
        self.slots[i] = Slot {
            key,
            value,
            generation: self.generation,
        };
        self.len += 1;
    }

    fn grow(&mut self) {
        let old = std::mem::take(&mut self.slots);
        self.slots = vec![Slot::default(); old.len() * 2];
        for slot in old.into_iter().filter(|s| s.generation == self.generation) {
            let i = self.find(slot.key);
            self.slots[i] = slot;
        }
    }
}
