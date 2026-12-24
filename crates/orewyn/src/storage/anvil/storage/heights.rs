//! The blending heights that generation computed, which a save writes into the
//! `blending_data` of their old chunk.

use std::collections::BTreeMap;

use orewyn_shared::world::ChunkPos;

use crate::wire::{Nbt, NbtCompound, NbtList};

/// The heights by old chunk. They stay for as long as the world is open, since a chunk in
/// memory was loaded without them and would be saved without them again.
// ponytail: 64 bytes for each old chunk that generation blended with. Upgrade path: drop an
// entry once its chunk was saved and unloaded.
#[derive(Default)]
pub(super) struct Heights(BTreeMap<ChunkPos, Vec<f32>>);

impl Heights {
    pub(super) fn keep(&mut self, pos: ChunkPos, heights: &[f32]) {
        self.0.insert(pos, heights.to_vec());
    }

    /// Puts the heights of the chunk at `pos` into `nbt`, if the chunk is old.
    pub(super) fn add_to(&self, pos: ChunkPos, nbt: &mut NbtCompound) {
        let Some(heights) = self.0.get(&pos) else {
            return;
        };
        let Some(Nbt::Compound(data)) = nbt.get("blending_data") else {
            return;
        };
        let mut data = data.clone();
        // A list of floats only fails on mixed types.
        if let Ok(list) = NbtList::new(heights.iter().map(|h| Nbt::Float(*h)).collect()) {
            data.insert("heights", Nbt::List(list));
            nbt.insert("blending_data", Nbt::Compound(data));
        }
    }
}
