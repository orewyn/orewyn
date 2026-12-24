//! A native flat generator for tests: bedrock at the bottom of the dimension and 126 blocks of
//! stone above it. Without sky light, each chunk also has a glowstone lamp on the floor.

use std::sync::Arc;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockRegistry, Chunk, DimensionType, HeightmapKind, Status, StatusPlan,
};

pub struct Flat {
    pub bedrock: u32,
    pub stone: u32,
    pub glowstone: u32,
}

/// The block states of the vanilla report in `data/vanilla`.
pub fn registry() -> BlockRegistry {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/blocks.json"
    );
    let text = std::fs::read_to_string(path).expect("run `cargo xtask extract-data`");
    BlockRegistry::from_report(&text).expect("the block report")
}

pub fn flat() -> Arc<Flat> {
    let r = registry();
    let id = |n: &str| r.state_id(n, &[]).expect("a block of the report");
    Arc::new(Flat {
        bedrock: id("minecraft:bedrock"),
        stone: id("minecraft:stone"),
        glowstone: id("minecraft:glowstone"),
    })
}

impl WorldGenerator for Flat {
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
        let bottom = chunk.dimension.min_y;
        for y in bottom..=bottom + 126 {
            let state = if y == bottom {
                self.bedrock
            } else {
                self.stone
            };
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set_block(x0 + x, y, z0 + z, state);
                }
            }
        }
        if !chunk.dimension.sky_light {
            chunk.set_block(x0 + 8, bottom + 127, z0 + 8, self.glowstone);
        }
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, [127; 256]);
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
        Some((0, 63, 0))
    }

    fn dimension_types(&self, _: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![
            DimensionType::OVERWORLD.to_owned(),
            DimensionType::THE_NETHER.to_owned(),
            DimensionType::THE_END.to_owned(),
        ])
    }
}
