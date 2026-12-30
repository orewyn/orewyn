//! The world of these tests.

use std::sync::Arc;

use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Status, StatusPlan};

use crate::common::flat::Flat;

/// The flat world, with a wall east of the spawn point and a pool of lava in the floor
/// beside the south end of the wall.
pub(super) struct Arena {
    pub(super) flat: Arc<Flat>,
    pub(super) lava: u32,
    /// The biome of every block, when it is not the default one.
    pub(super) biome: Option<u32>,
}

/// The columns of the lava, `x` then `z`.
const LAVA: ([i32; 2], [i32; 2]) = ([2, 6], [4, 6]);
/// The wall stands at this `x`, from `-3` to `3`.
pub(super) const WALL: i32 = 4;

pub(super) fn in_lava(x: f64, z: f64) -> bool {
    let ([x0, x1], [z0, z1]) = LAVA;
    x >= f64::from(x0) && x < f64::from(x1 + 1) && z >= f64::from(z0) && z < f64::from(z1 + 1)
}

impl WorldGenerator for Arena {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.flat.generate(ctx, chunk, status, near)?;
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let ([lx0, lx1], [lz0, lz1]) = LAVA;
        for (x, z) in (x0..x0 + 16).flat_map(|x| (z0..z0 + 16).map(move |z| (x, z))) {
            if (lx0..=lx1).contains(&x) && (lz0..=lz1).contains(&z) {
                chunk.set_block(x, 62, z, self.lava);
            }
            if x == WALL && (-3..=3).contains(&z) {
                chunk.set_block(x, 63, z, self.flat.stone);
                chunk.set_block(x, 64, z, self.flat.stone);
            }
        }
        if let Some(biome) = self.biome {
            let bottom = chunk.dimension.min_y;
            // Around the floor, which is where mobs may stand.
            for (x, z) in (x0..x0 + 16).flat_map(|x| (z0..z0 + 16).map(move |z| (x, z))) {
                for y in bottom..80 {
                    chunk.set_biome(x, y, z, biome);
                }
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.flat.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}
