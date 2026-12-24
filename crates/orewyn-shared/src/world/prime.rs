//! The heightmaps of a chunk from its blocks, for chunks that have none: freshly generated
//! or upgraded from an older version.

use crate::world::prelude::*;
use crate::world::{BlockRegistry, Chunk, HeightmapKind};

fn is_air(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

fn is_fluid(name: &str) -> bool {
    matches!(
        name,
        "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column"
    )
}

impl Chunk {
    /// Sets all six heightmaps from the block names.
    // ponytail: air is free; for the ocean floor, fluids are free too and everything else
    // blocks. That is right for cubes and fluids. Upgrade path: collision and leaf data from
    // the block report.
    pub fn prime_heightmaps(&mut self, blocks: &BlockRegistry) {
        let min_y = self.dimension.min_y;
        let top = min_y + self.dimension.height - 1;
        let (x0, z0) = (self.pos.x * 16, self.pos.z * 16);
        let mut surface = Box::new([0_u16; 256]);
        let mut floor = Box::new([0_u16; 256]);
        let columns = (0..16).flat_map(|z| (0..16).map(move |x| (x0 + x, z0 + z)));
        for ((s, f), (x, z)) in surface.iter_mut().zip(floor.iter_mut()).zip(columns) {
            let mut found = (None, None);
            for y in (min_y..=top).rev() {
                let name = self
                    .block(x, y, z)
                    .and_then(|id| blocks.block_name(id))
                    .unwrap_or("minecraft:air");
                if !is_air(name) {
                    found.0 = found.0.or(Some(y));
                    if !is_fluid(name) {
                        found.1 = Some(y);
                        break;
                    }
                }
            }
            let at = |v: Option<i32>| v.map_or(0, |y| u16::try_from(y + 1 - min_y).unwrap_or(0));
            (*s, *f) = (at(found.0), at(found.1));
        }
        // Motion blocking counts a fluid as blocking, so it follows the surface.
        for (kind, map) in [
            (HeightmapKind::WorldSurfaceWg, &surface),
            (HeightmapKind::WorldSurface, &surface),
            (HeightmapKind::MotionBlocking, &surface),
            (HeightmapKind::MotionBlockingNoLeaves, &surface),
            (HeightmapKind::OceanFloorWg, &floor),
            (HeightmapKind::OceanFloor, &floor),
        ] {
            self.heightmaps.set_map(kind, **map);
        }
    }
}
