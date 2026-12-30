//! A chunk section: 16 by 16 by 16 blocks, and 4 by 4 by 4 biome cells.

use crate::world::palette::{PalettedContainer, Strategy};

/// The index of a block in a chunk section: `y * 256 + z * 16 + x`, each 0 to 15.
#[must_use]
pub fn block_index(x: usize, y: usize, z: usize) -> usize {
    ((y & 15) << 8) | ((z & 15) << 4) | (x & 15)
}

/// The index of a biome: one for each block, so the same as [`block_index`].
#[must_use]
pub fn biome_index(x: usize, y: usize, z: usize) -> usize {
    block_index(x, y, z)
}

/// The block states and biomes of one chunk section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSection {
    /// 4096 block state IDs.
    pub blocks: PalettedContainer,
    /// 4096 biome IDs.
    pub biomes: PalettedContainer,
}

impl ChunkSection {
    /// A chunk section of one block state and one biome.
    #[must_use]
    pub fn filled(blocks: Strategy, block: u32, biomes: Strategy, biome: u32) -> Self {
        Self {
            blocks: PalettedContainer::filled(blocks, block),
            biomes: PalettedContainer::filled(biomes, biome),
        }
    }

    /// Packs both containers ([`PalettedContainer::pack`]).
    pub fn pack(&mut self) {
        self.blocks.pack();
        self.biomes.pack();
    }

    /// The block state at a position inside the chunk section.
    #[must_use]
    #[inline]
    pub fn block(&self, x: usize, y: usize, z: usize) -> u32 {
        self.blocks.get(block_index(x, y, z))
    }

    /// Sets a block state and returns the old one.
    pub fn set_block(&mut self, x: usize, y: usize, z: usize, state: u32) -> u32 {
        self.blocks.set(block_index(x, y, z), state)
    }

    /// The biome at a position inside the chunk section.
    #[must_use]
    pub fn biome(&self, x: usize, y: usize, z: usize) -> u32 {
        self.biomes.get(biome_index(x, y, z))
    }

    /// Sets the biome of the cell that holds a position and returns the old one.
    pub fn set_biome(&mut self, x: usize, y: usize, z: usize, biome: u32) -> u32 {
        self.biomes.set(biome_index(x, y, z), biome)
    }

    /// How many blocks are not air, for the block count in the chunk packet. `is_air` says
    /// which state IDs are air.
    #[must_use]
    pub fn non_air(&self, is_air: impl Fn(u32) -> bool) -> u16 {
        let n = (0..4096).filter(|i| !is_air(self.blocks.get(*i))).count();
        u16::try_from(n).unwrap_or(u16::MAX)
    }
}
