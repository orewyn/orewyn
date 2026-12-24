//! `StructurePiece.createChest` and `reorient`: chests that face away from a wall.

use super::{Ctx, Frame, Pos, Site, State, flag};
use crate::vanilla::worldgen::features::Dir;
use crate::vanilla::worldgen::features::Region;
use crate::vanilla::worldgen::random::RandomSource;

impl Frame {
    /// `createChest`: a chest with a loot table at the local position `at`, once.
    pub fn create_chest(&self, ctx: &mut Ctx<'_>, site: &Site, at: Pos, table: &str) {
        let pos = self.world(at);
        if !site.chunk_box.contains(pos) || name(ctx.region, pos) == "minecraft:chest" {
            return;
        }
        let state = reorient(ctx.region, pos);
        ctx.region.set(pos[0], pos[1], pos[2], state);
        let seed = ctx.random.next_long();
        ctx.region.set_loot(pos, table, seed);
    }
}

fn name(region: &Region, [x, y, z]: Pos) -> &str {
    region.shared.registry.name(region.get(x, y, z))
}

/// `StructurePiece.reorient`: the chest state at `pos`.
#[must_use]
pub fn reorient(region: &Region, pos: Pos) -> State {
    let registry = &region.shared.registry;
    let chest = registry.default_state("minecraft:chest").unwrap_or(0);
    let opaque = |d: Dir| {
        let [x, y, z] = d.from(pos);
        region.has(x, y, z, flag::SOLID_RENDER)
    };
    let mut neighbour = None;
    for dir in Dir::HORIZONTAL {
        if name(region, dir.from(pos)) == "minecraft:chest" {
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
