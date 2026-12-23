//! `StructurePiece.createChest` and `reorient`.

use super::{Ctx, Frame, Pos, Site, State, flag};
use crate::worldgen::features::{Dir, Region};
use crate::worldgen::random::RandomSource;

impl Frame {
    /// `createChest`: a chest at the local position `at` with the loot table `table`, turned
    /// away from the walls around it. Draws the loot seed only when it places one here.
    pub fn create_chest(&self, ctx: &mut Ctx<'_>, site: &Site, at: Pos, table: &str) {
        let pos = self.world(at);
        if !site.chunk_box.contains(pos) || is_chest(ctx.region, pos) {
            return;
        }
        let state = reoriented_chest(ctx.region, pos);
        ctx.region.set(pos[0], pos[1], pos[2], state);
        if is_chest(ctx.region, pos) {
            let seed = ctx.random.next_long();
            ctx.region.set_loot(pos, table, seed);
        }
    }
}

fn is_chest(region: &Region, [x, y, z]: Pos) -> bool {
    region.shared.registry.name(region.get(x, y, z)) == "minecraft:chest"
}

/// `StructurePiece.reorient`: the chest state to place at `pos`, facing away from the wall.
pub(crate) fn reoriented_chest(region: &Region, pos: Pos) -> State {
    let registry = &region.shared.registry;
    let chest = registry.default_state("minecraft:chest").unwrap_or(0);
    let opaque = |d: Dir| {
        let [x, y, z] = d.from(pos);
        region.has(x, y, z, flag::SOLID_RENDER)
    };
    let mut neighbour = None;
    for dir in Dir::HORIZONTAL {
        if is_chest(region, dir.from(pos)) {
            return chest;
        }
        if opaque(dir) {
            if neighbour.is_some() {
                neighbour = None;
                break;
            }
            neighbour = Some(dir);
        }
    }
    let facing = neighbour.map_or_else(
        || {
            // The default facing is north.
            let mut facing = Dir::North;
            if opaque(facing) {
                facing = facing.opposite();
            }
            if opaque(facing) {
                facing = clockwise(facing);
            }
            if opaque(facing) {
                facing = facing.opposite();
            }
            facing
        },
        Dir::opposite,
    );
    registry.with(chest, "facing", facing.name())
}

fn clockwise(dir: Dir) -> Dir {
    match dir {
        Dir::North => Dir::East,
        Dir::East => Dir::South,
        Dir::South => Dir::West,
        _ => Dir::North,
    }
}
