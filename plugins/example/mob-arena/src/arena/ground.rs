//! The floor and what stands on it.

use orewyn::satchel::blueprint::Blueprint;
use orewyn::satchel::geom::BlockPos;

use super::{FLOOR_Y, scatter, within};

/// The outermost radius of the arena, under the seats.
pub(super) const OUTER: i32 = 23;

/// A stone base, and on it the sand floor with its rings and paths.
pub(super) fn floor(b: &mut Blueprint) {
    for x in -OUTER..=OUTER {
        for z in (-OUTER..=OUTER).filter(|&z| within(x, z, OUTER)) {
            b.fill(
                BlockPos::new(x, FLOOR_Y - 3, z),
                BlockPos::new(x, FLOOR_Y - 1, z),
                "minecraft:stone",
            );
            b.set(BlockPos::new(x, FLOOR_Y, z), surface(x, z));
        }
    }
}

fn surface(x: i32, z: i32) -> &'static str {
    let ring = |r| within(x, z, r) && !within(x, z, r - 1);
    if within(x, z, 2) {
        "minecraft:chiseled_stone_bricks"
    } else if ring(7) || ring(13) {
        "minecraft:cut_red_sandstone"
    } else if x.abs() <= 1 || z.abs() <= 1 {
        "minecraft:stone_bricks"
    } else if scatter(x, FLOOR_Y, z) < 12 {
        "minecraft:sandstone"
    } else {
        "minecraft:smooth_sandstone"
    }
}

/// Four pillars with soul lanterns, one in each quarter.
pub(super) fn braziers(b: &mut Blueprint) {
    for (x, z) in [(-10, -10), (-10, 10), (10, -10), (10, 10)] {
        b.fill(
            BlockPos::new(x, FLOOR_Y + 1, z),
            BlockPos::new(x, FLOOR_Y + 2, z),
            "minecraft:polished_blackstone_bricks",
        );
        b.set(BlockPos::new(x, FLOOR_Y + 3, z), "minecraft:soul_lantern");
    }
}
