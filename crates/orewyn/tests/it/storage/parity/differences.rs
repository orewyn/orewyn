//! What differs between a chunk of vanilla and the generated one.

use orewyn_shared::world::{Chunk, ChunkPos};

use super::Case;

impl Case {
    /// Whether vanilla's block ticks made the difference: a magma block or soul sand turns the
    /// water above it into a bubble column, cell by cell upwards.
    fn bubbled(
        &self,
        want: &Chunk,
        [x, y, z]: [i32; 3],
        got: &impl Fn([i32; 3]) -> Option<u32>,
        ticked: &[[i32; 3]],
    ) -> bool {
        let below = [x, y - 1, z];
        self.name_of(want.block(x, y, z).unwrap()) == "minecraft:bubble_column"
            && self.name_of(got([x, y, z]).unwrap()) == "minecraft:water"
            && (ticked.contains(&below)
                || got(below).is_some_and(|b| {
                    matches!(
                        self.name_of(b),
                        "minecraft:magma_block" | "minecraft:soul_sand"
                    )
                }))
    }

    /// The blocks of the chunk at `pos` that differ, `got` being the generated state at a
    /// position. Vanilla ticks fluids when it promotes a chunk and for a while after, so a fluid
    /// flows into its surroundings. That is the fluid step, not generation: what the flow did (see
    /// [`washed`]) is counted as spread instead, and so are the bubble columns its block ticks
    /// made.
    pub fn block_differences(
        &self,
        want: &Chunk,
        pos: ChunkPos,
        got: impl Fn([i32; 3]) -> Option<u32>,
    ) -> (Vec<[i32; 3]>, usize) {
        let extent = self.stem.dimension;
        let (x0, z0) = (pos.x * 16, pos.z * 16);
        let mut real = Vec::new();
        for y in extent.min_y..extent.min_y + extent.height {
            for z in z0..z0 + 16 {
                for x in x0..x0 + 16 {
                    if want.block(x, y, z) != got([x, y, z]) {
                        real.push([x, y, z]);
                    }
                }
            }
        }
        let mut spread: Vec<[i32; 3]> = Vec::new();
        loop {
            let (hit, rest): (Vec<_>, Vec<_>) = real.into_iter().partition(|at| {
                self.bubbled(want, *at, &got, &spread) || self.washed(want, pos, *at, &got, &spread)
            });
            real = rest;
            if hit.is_empty() {
                return (real, spread.len());
            }
            spread.extend(hit);
        }
    }

    /// How many biome cells (4 by 4 by 4 blocks) of the chunk differ.
    pub fn biome_differences(&self, want: &Chunk, got: &Chunk) -> usize {
        let extent = self.stem.dimension;
        let (x0, z0) = (got.pos.x * 16, got.pos.z * 16);
        let mut differ = 0;
        for y in (extent.min_y..extent.min_y + extent.height).step_by(4) {
            for z in (z0..z0 + 16).step_by(4) {
                for x in (x0..x0 + 16).step_by(4) {
                    differ += usize::from(want.biome(x, y, z) != got.biome(x, y, z));
                }
            }
        }
        differ
    }
}
