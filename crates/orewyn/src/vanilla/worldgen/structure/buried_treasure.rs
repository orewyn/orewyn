//! `BuriedTreasurePiece`: one chest, under the sand at the first rock below the ocean floor.

use std::rc::Rc;

use orewyn_shared::world::Compound;
use orewyn_shared::world::structures::SavedPiece;

use super::coded::Frame;
use super::geom::{BBox, Pos};
use super::piece::{Site, StructurePiece};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::{Heightmap, State, flag};

/// The blocks under which the chest is buried.
const ROCKS: [&str; 5] = [
    "minecraft:sandstone",
    "minecraft:stone",
    "minecraft:andesite",
    "minecraft:granite",
    "minecraft:diorite",
];

/// `Direction.values()`, as steps.
const SIDES: [Pos; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

#[derive(Debug)]
struct Treasure {
    frame: Frame,
}

/// The treasure that starts in chunk `(cx, cz)`.
pub(super) fn piece((cx, cz): (i32, i32)) -> Rc<dyn StructurePiece> {
    // The height is found when the chunk is decorated.
    let at = [cx * 16 + 9, 90, cz * 16 + 9];
    let frame = Frame::new(BBox { min: at, max: at }, None, 0);
    Rc::new(Treasure { frame })
}

fn open(ctx: &Ctx<'_>, state: State) -> bool {
    let registry = &ctx.region.shared.registry;
    registry.has(state, flag::AIR)
        || matches!(registry.name(state), "minecraft:water" | "minecraft:lava")
}

/// Walls the chest in, so that it does not lie open on a side.
fn cover(ctx: &mut Ctx<'_>, [x, y, z]: Pos, below: State) {
    let current = ctx.region.get(x, y, z);
    let sand = ctx.region.shared.registry.default_state("minecraft:sand");
    let soft = if open(ctx, current) {
        sand.unwrap_or_default()
    } else {
        current
    };
    for (side, [dx, dy, dz]) in SIDES.into_iter().enumerate() {
        let (nx, ny, nz) = (x + dx, y + dy, z + dz);
        if !open(ctx, ctx.region.get(nx, ny, nz)) {
            continue;
        }
        let up = side == 1;
        let floating = open(ctx, ctx.region.get(nx, ny - 1, nz));
        let state = if floating && !up { below } else { soft };
        ctx.region.set(nx, ny, nz, state);
    }
}

impl StructurePiece for Treasure {
    fn bounding_box(&self) -> BBox {
        self.frame.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        let [x, top, z] = self.frame.bbox().min;
        let mut y = ctx.region.height(Heightmap::OceanFloorWg, x, z);
        while y > ctx.region.min_y() {
            let below = ctx.region.get(x, y - 1, z);
            if ROCKS.contains(&ctx.region.shared.registry.name(below)) {
                cover(ctx, [x, y, z], below);
                self.frame.move_by([0, y - top, 0]);
                // The frame has no orientation, so its local positions are world positions.
                let table = "minecraft:chests/buried_treasure";
                self.frame.create_chest(ctx, site, [x, y, z], table);
                break;
            }
            y -= 1;
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let piece = self.frame.saved("minecraft:btp", Compound::default());
        Some(SavedPiece::Coded(piece))
    }
}
