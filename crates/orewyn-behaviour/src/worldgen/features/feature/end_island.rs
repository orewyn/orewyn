//! `end_island`: a cone of end stone below the origin.

use super::Ctx;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

/// Places a small end island.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let Some(stone) = ctx
        .region
        .shared
        .registry
        .default_state("minecraft:end_stone")
    else {
        return false;
    };
    let mut size = java::i2f(ctx.random.next_int_bounded(3)) + 4.0;
    let mut dy = 0;
    while size > 0.5 {
        let (low, high) = (java::f2i((-size).floor()), java::f2i(size.ceil()));
        for dx in low..=high {
            for dz in low..=high {
                if java::i2f(dx * dx + dz * dz) <= (size + 1.0) * (size + 1.0) {
                    let [x, y, z] = origin;
                    ctx.region.set(x + dx, y + dy, z + dz, stone);
                }
            }
        }
        size -= java::i2f(ctx.random.next_int_bounded(2)) + 0.5;
        dy -= 1;
    }
    true
}
