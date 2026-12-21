//! Keeping the heightmaps of a column right after its blocks change.

use crate::chunk::Chunk;
use crate::heightmap::HeightmapKind;
use crate::registry::BlockRegistry;

fn is_fluid(name: &str) -> bool {
    matches!(
        name,
        "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column"
    )
}

impl Chunk {
    /// Computes the heightmaps of the column at `x`, `z` (0 to 15 each) again from its blocks.
    /// A map that the chunk does not have stays absent.
    // ponytail: air is free; fluids are free for the ocean floor, and everything else blocks.
    // Right for cubes and fluids, wrong for plants and leaves. Upgrade path: collision and leaf
    // data from the block report.
    pub fn refresh_column(&mut self, x: usize, z: usize, blocks: &BlockRegistry) {
        let min_y = self.dimension.min_y;
        let top = min_y + self.dimension.height - 1;
        let bx = self.pos.x * 16 + i32::from(u8::try_from(x & 15).unwrap_or(0));
        let bz = self.pos.z * 16 + i32::from(u8::try_from(z & 15).unwrap_or(0));
        let (mut surface, mut floor) = (None, None);
        for y in (min_y..=top).rev() {
            let Some(id) = self.block(bx, y, bz) else {
                continue;
            };
            if blocks.is_air(id) {
                continue;
            }
            surface = surface.or(Some(y));
            if !is_fluid(blocks.block_name(id).unwrap_or("")) {
                floor = Some(y);
                break;
            }
        }
        let at = |v: Option<i32>| v.map_or(0, |y| u16::try_from(y + 1 - min_y).unwrap_or(0));
        for kind in HeightmapKind::ALL {
            let v = match kind {
                HeightmapKind::OceanFloor | HeightmapKind::OceanFloorWg => at(floor),
                _ => at(surface),
            };
            self.heightmaps.set(kind, x, z, v);
        }
    }
}
