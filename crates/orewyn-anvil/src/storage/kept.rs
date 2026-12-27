//! What a save writes into `blending_data` that the chunk in memory lacks: the heights
//! that generation computed, and the data of a half-made chunk that generation decorated.

use std::collections::BTreeMap;

use orewyn_shared::world::ChunkPos;

use crate::wire::{Nbt, NbtCompound, NbtList};

const KEY: &str = "blending_data";

/// Both stay for as long as the world is open, since a chunk in memory was loaded without
/// them and would be saved without them again.
// ponytail: an entry for each old chunk that generation blended with, under 200 bytes.
// Upgrade path: drop an entry once its chunk was saved and unloaded.
#[derive(Default)]
pub(super) struct KeptBlending {
    data: BTreeMap<ChunkPos, NbtCompound>,
    heights: BTreeMap<ChunkPos, Vec<f32>>,
}

impl KeptBlending {
    pub(super) fn keep_data(&mut self, pos: ChunkPos, data: NbtCompound) {
        self.data.insert(pos, data);
    }

    pub(super) fn keep_heights(&mut self, pos: ChunkPos, heights: &[f32]) {
        self.heights.insert(pos, heights.to_vec());
    }

    /// Completes the `blending_data` in the NBT of the chunk at `pos`.
    pub(super) fn add_to(&self, pos: ChunkPos, nbt: &mut NbtCompound) {
        let stored = nbt.get(KEY).and_then(Nbt::as_compound);
        let Some(mut data) = stored.or_else(|| self.data.get(&pos)).cloned() else {
            return;
        };
        if let Some(heights) = self.heights.get(&pos) {
            // A list of floats only fails on mixed types.
            if let Ok(list) = NbtList::new(heights.iter().map(|h| Nbt::Float(*h)).collect()) {
                data.insert("heights", Nbt::List(list));
            }
        }
        nbt.insert(KEY, Nbt::Compound(data));
    }
}
