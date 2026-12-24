//! `Level.getBlockRandomPos`: the cheap generator that picks blocks of a chunk.

use crate::vanilla::rules::BlockPos;

/// The addend of the generator.
const ADDEND: i32 = 1_013_904_223;

/// The block picker of a level. Vanilla seeds it at random; give it a seed to
/// repeat a run.
#[derive(Debug, Clone, Copy)]
pub struct BlockRandom(i32);

impl BlockRandom {
    /// A picker with this state.
    #[must_use]
    pub const fn new(seed: i32) -> Self {
        Self(seed)
    }

    /// A block of the chunk section whose lowest corner is `(x, y, z)`.
    pub fn pick(&mut self, x: i32, y: i32, z: i32) -> BlockPos {
        self.0 = self.0.wrapping_mul(3).wrapping_add(ADDEND);
        let v = self.0 >> 2;
        BlockPos::new(x + (v & 15), y + ((v >> 16) & 15), z + ((v >> 8) & 15))
    }
}
