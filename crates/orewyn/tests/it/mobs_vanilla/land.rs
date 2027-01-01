//! The world of [`super::looks`]: one layer of ground at the bottom of the world.

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockPos, Chunk, DimensionType, HeightmapKind, PalettedContainer, Status, StatusPlan,
};

/// One layer of ground at the bottom of the world, all of one biome. The spawn cycle draws a
/// height between the bottom and the ground, so a thin world has a herd in its first cycle.
pub(super) struct Land {
    pub(super) ground: u32,
    pub(super) stone: u32,
    pub(super) biome: u32,
}

/// The height that mobs and players stand at.
pub(super) const FEET: i32 = -63;

/// The ground reaches this far from the spawn point, and stone lies beyond. A client with a
/// view distance of 4 is told of entities up to 64 blocks away, so no animal can spawn out of
/// its sight and fill the cap.
const MEADOW: i32 = 60;

impl WorldGenerator for Land {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                let near = x * x + z * z <= MEADOW * MEADOW;
                let block = if near { self.ground } else { self.stone };
                chunk.set_block(x, FEET - 1, z, block);
            }
        }
        for section in &mut chunk.sections {
            section.biomes = PalettedContainer::filled(section.biomes.strategy(), self.biome);
        }
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, [1; 256]);
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        Some([0, FEET, 0].into())
    }

    fn dimension_types(&self, _: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![DimensionType::OVERWORLD.to_owned()])
    }
}
