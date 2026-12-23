//! `StructurePiece.createChest`: a chest turned away from its walls, with a loot table.

use super::super::geom::Pos;
use super::super::piece::Site;
use crate::worldgen::features::feature::{Ctx, reorient_chest};
use crate::worldgen::random::RandomSource;

/// Places a chest at the world position `at` that fills from `table` when it is opened.
/// Nothing happens outside the chunk or where a chest already stands, and nothing is drawn.
pub fn create_chest(ctx: &mut Ctx<'_>, site: &Site, at: Pos, table: &str) {
    let [x, y, z] = at;
    let registry = &ctx.region.shared.registry;
    if !site.chunk_box.contains(at) || registry.name(ctx.region.get(x, y, z)) == "minecraft:chest" {
        return;
    }
    let state = reorient_chest(ctx, at);
    ctx.region.set(x, y, z, state);
    let seed = ctx.random.next_long();
    ctx.region.set_loot(at, table, seed);
}
