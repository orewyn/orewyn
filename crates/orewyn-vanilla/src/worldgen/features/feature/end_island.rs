//! `end_island`: a cone of end stone below the origin.

use super::Ctx;
use crate::worldgen::random::RandomSource;

/// `EndIslandFeature.place`.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let Some(stone) = ctx
        .region
        .shared
        .registry
        .default_state("minecraft:end_stone")
    else {
        return false;
    };
    let mut size = ctx.random.next_int_bounded(3) as f32 + 4.0;
    let mut dy = 0;
    while size > 0.5 {
        let (low, high) = ((-size).floor() as i32, size.ceil() as i32);
        for dx in low..=high {
            for dz in low..=high {
                if (dx * dx + dz * dz) as f32 <= (size + 1.0) * (size + 1.0) {
                    let [x, y, z] = origin;
                    ctx.region.set(x + dx, y + dy, z + dz, stone);
                }
            }
        }
        size -= ctx.random.next_int_bounded(2) as f32 + 0.5;
        dy -= 1;
    }
    true
}
