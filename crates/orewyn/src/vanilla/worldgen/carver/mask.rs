//! `CarverOutput` and `CarvingMask`.

use crate::vanilla::worldgen::math::java;

/// Where a carver writes: block offsets inside the chunk, and a Y range.
pub trait CarverOutput {
    /// `carve(x, y, z)`: `x` and `z` are 0 to 15.
    fn carve(&mut self, x: i32, y: i32, z: i32);
    /// The lowest Y a carver may write.
    fn min_y(&self) -> i32;
    /// The highest Y a carver may write.
    fn max_y(&self) -> i32;
}

/// `CarvingMask`: one bit for each block of a chunk column range.
#[derive(Clone, Debug)]
pub struct CarvingMask {
    min_y: i32,
    max_y: i32,
    height: usize,
    bits: Vec<u64>,
}

impl CarvingMask {
    /// An empty mask for Y `min_y..=max_y`.
    #[must_use]
    pub fn new(min_y: i32, max_y: i32) -> Self {
        let height = java::index((max_y - min_y + 1).max(0));
        Self {
            min_y,
            max_y,
            height,
            bits: vec![0; (256 * height).div_ceil(64)],
        }
    }

    fn index(&self, x: i32, y: i32, z: i32) -> usize {
        java::index(z + (x << 4)) * self.height + java::index(y - self.min_y)
    }

    /// Whether any block is carved.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|w| *w == 0)
    }

    /// `Column.isCarved(y)`: false outside the mask's Y range.
    #[must_use]
    pub fn is_carved(&self, x: i32, y: i32, z: i32) -> bool {
        if y < self.min_y || y > self.max_y {
            return false;
        }
        let i = self.index(x, y, z);
        self.bits[i / 64] >> (i % 64) & 1 == 1
    }

    /// Drops every block of the mask that `keep` refuses (`CarvingMask.applyFilter`).
    pub fn retain(&mut self, keep: impl Fn(i32, i32, i32) -> bool) {
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
            for y in self.min_y..=self.max_y {
                if self.is_carved(x, y, z) && !keep(x, y, z) {
                    let i = self.index(x, y, z);
                    self.bits[i / 64] &= !(1 << (i % 64));
                }
            }
        }
    }

    /// How many blocks are carved.
    #[must_use]
    pub fn count(&self) -> usize {
        self.bits.iter().map(|w| w.count_ones() as usize).sum()
    }
}

impl CarverOutput for CarvingMask {
    fn carve(&mut self, x: i32, y: i32, z: i32) {
        let i = self.index(x, y, z);
        self.bits[i / 64] |= 1 << (i % 64);
    }

    fn min_y(&self) -> i32 {
        self.min_y
    }

    fn max_y(&self) -> i32 {
        self.max_y
    }
}
