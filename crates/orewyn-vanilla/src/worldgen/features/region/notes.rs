//! What a structure piece keeps between the chunks that it is placed in, such as the height it
//! settled on. A piece holds no state of its own, because a served chunk must not depend on
//! what its worker decorated before (ADR 0370): the value is kept in the chunks that the piece
//! meets, and travels with their decorations.

use super::Region;

impl Region {
    /// The value kept under `key`, as the chunk being decorated holds it.
    #[must_use]
    pub fn note(&self, key: [i32; 3]) -> Option<[i32; 2]> {
        self.chunk(self.center)?.note(key)
    }

    /// Keeps `value` under `key` in every chunk from `min` to `max` that the region holds.
    pub fn keep_note(
        &mut self,
        key: [i32; 3],
        value: [i32; 2],
        (min, max): ((i32, i32), (i32, i32)),
    ) {
        for x in min.0..=max.0 {
            for z in min.1..=max.1 {
                if let Some(chunk) = self.chunk_mut((x, z)) {
                    chunk.notes.insert(key, value);
                }
            }
        }
    }
}

impl super::ChunkData {
    /// The value kept under `key` in this chunk.
    #[must_use]
    pub fn note(&self, key: [i32; 3]) -> Option<[i32; 2]> {
        self.notes.get(&key).copied()
    }
}
