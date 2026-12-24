//! The heights, densities and biomes of one column of an old chunk.

use std::sync::Arc;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::provider::OldChunk;

use super::ground::Ground;
use crate::vanilla::worldgen::math::java;

/// The old chunk and what reading a column of it needs.
pub(super) struct Reader<'a> {
    pub(super) old: &'a OldChunk,
    pub(super) ground: &'a Ground,
    pub(super) biomes: &'a BiomeRegistry,
}

impl Reader<'_> {
    fn state(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let pos = self.old.chunk.pos;
        self.old.chunk.block(pos.x * 16 + x, y, pos.z * 16 + z)
    }

    /// The highest surface block, or the bottom of the old terrain.
    pub(super) fn height(&self, x: i32, z: i32) -> i32 {
        let min_y = self.old.min_section * 16;
        (min_y + 1..self.old.max_section * 16)
            .rev()
            .find(|y| {
                self.state(x, *y, z)
                    .is_some_and(|s| self.ground.is_surface(s))
            })
            .unwrap_or(min_y)
    }

    /// Solid (1) or not (-1), smoothed over 15 blocks, one value every 8 blocks, with the
    /// two around the surface set so that the surface stays at `height`.
    pub(super) fn densities(&self, x: i32, z: i32, height: i32) -> Vec<f32> {
        let cells = java::index((self.old.max_section - self.old.min_section) * 2);
        let mut densities = vec![-1.0_f32; cells];
        let mut y = self.old.max_section * 16;
        let mut read = || {
            y -= 1;
            let solid = self
                .state(x, y, z)
                .is_some_and(|s| self.ground.is_ground(s));
            if solid { 1.0_f32 } else { -1.0 }
        };
        let mut last: f32 = (0..7).map(|_| read()).sum();
        for i in (0..cells.saturating_sub(1)).rev() {
            let one = read();
            let current: f32 = (0..7).map(|_| read()).sum();
            densities[i] = (last + one + current) / 15.0;
            last = current;
        }
        let surface = height.div_euclid(8) - (self.old.min_section * 2 + 1);
        let surface = usize::try_from(surface).ok().filter(|s| s + 1 < cells);
        if let Some(surface) = surface {
            let in_cell = (java::i2f(height) + 0.5) % 8.0 / 8.0;
            let above = (1.0 - in_cell) / in_cell;
            let max = above.max(1.0) * 0.25;
            densities[surface + 1] = -above / max;
            densities[surface] = 1.0 / max;
        }
        densities
    }

    /// The biome of every fourth block from the bottom of the old terrain up.
    pub(super) fn biomes(&self, x: i32, z: i32) -> Result<Vec<Arc<str>>, String> {
        let chunk = &self.old.chunk;
        let dimension = chunk.dimension;
        let top = dimension.min_y + dimension.height - 1;
        let (bx, bz) = (
            chunk.pos.x * 16 + ((x + 2) & 15),
            chunk.pos.z * 16 + ((z + 2) & 15),
        );
        (self.old.min_section * 4..self.old.max_section * 4)
            .map(|quart| {
                let y = (quart * 4 + 2).clamp(dimension.min_y, top);
                chunk
                    .biome(bx, y, bz)
                    .and_then(|id| self.biomes.name(id))
                    .map(Arc::from)
                    .ok_or_else(|| format!("an old chunk at {bx} {bz} has an unknown biome"))
            })
            .collect()
    }
}
