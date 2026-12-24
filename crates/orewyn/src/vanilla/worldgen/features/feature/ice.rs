//! `blue_ice`.

use super::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::random::RandomSource;

/// The sea level of the overworld.
const SEA_LEVEL: i32 = 63;

fn is(region: &Region, [x, y, z]: [i32; 3], name: &str) -> bool {
    region.shared.registry.name(region.get(x, y, z)) == name
}

/// `BlueIceFeature`: a patch of blue ice on packed ice under water.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let below = Dir::Down.from(origin);
    if origin[1] > SEA_LEVEL - 1
        || !(is(ctx.region, origin, "minecraft:water") || is(ctx.region, below, "minecraft:water"))
        || !Dir::ALL
            .iter()
            .any(|&d| d != Dir::Down && is(ctx.region, d.from(origin), "minecraft:packed_ice"))
    {
        return false;
    }
    let registry = &ctx.region.shared.registry;
    let Some(blue) = registry.default_state("minecraft:blue_ice") else {
        return false;
    };
    ctx.region.set(origin[0], origin[1], origin[2], blue);
    for _ in 0..200 {
        let dy = ctx.random.next_int_bounded(5) - ctx.random.next_int_bounded(6);
        let spread = if dy < 2 { 3 + dy / 2 } else { 3 };
        if spread < 1 {
            continue;
        }
        let dx = ctx.random.next_int_bounded(spread) - ctx.random.next_int_bounded(spread);
        let dz = ctx.random.next_int_bounded(spread) - ctx.random.next_int_bounded(spread);
        let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
        let open = ctx.region.is_air(pos[0], pos[1], pos[2])
            || ["minecraft:water", "minecraft:packed_ice", "minecraft:ice"]
                .iter()
                .any(|n| is(ctx.region, pos, n));
        if open
            && Dir::ALL
                .iter()
                .any(|d| is(ctx.region, d.from(pos), "minecraft:blue_ice"))
        {
            ctx.region.set(pos[0], pos[1], pos[2], blue);
        }
    }
    true
}
