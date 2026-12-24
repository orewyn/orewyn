//! The modifiers that search the world: environment scans and layers.

use super::{BlockPredicate, Dir, Heightmap, IntProvider, Region, flag};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

pub(super) fn scan(
    region: &mut Region,
    origin: [i32; 3],
    dir: Dir,
    target: &BlockPredicate,
    allowed: &BlockPredicate,
    max_steps: i32,
    out: &mut Vec<[i32; 3]>,
) {
    let mut pos = origin;
    if !allowed.test(region, pos) {
        return;
    }
    for _ in 0..max_steps {
        if target.test(region, pos) {
            out.push(pos);
            return;
        }
        pos = dir.from(pos);
        if !region.in_height(pos[1]) {
            return;
        }
        if !allowed.test(region, pos) {
            break;
        }
    }
    if target.test(region, pos) {
        out.push(pos);
    }
}

pub(super) fn count_on_every_layer(
    region: &mut Region,
    random: &mut WorldgenRandom,
    origin: [i32; 3],
    count: &IntProvider,
    out: &mut Vec<[i32; 3]>,
) {
    let mut layer = 0;
    loop {
        let mut found_any = false;
        let mut i = 0;
        while i < count.sample(random) {
            let x = random.next_int_bounded(16) + origin[0];
            let z = random.next_int_bounded(16) + origin[2];
            let start = region.height(Heightmap::MotionBlocking, x, z);
            let y = find_on_ground(region, x, start, z, layer);
            if y != i32::MAX {
                out.push([x, y, z]);
                found_any = true;
            }
            i += 1;
        }
        layer += 1;
        if !found_any {
            break;
        }
    }
}

fn find_on_ground(region: &Region, x: i32, y_start: i32, z: i32, layer_to_place_on: i32) -> i32 {
    let empty = |s| {
        let reg = &region.shared.registry;
        reg.has(s, flag::AIR) || matches!(reg.name(s), "minecraft:water" | "minecraft:lava")
    };
    let mut current_layer = 0;
    let mut current = region.get(x, y_start, z);
    let mut y = y_start;
    while y > region.min_y() {
        let below = region.get(x, y - 1, z);
        if !empty(below)
            && empty(current)
            && region.shared.registry.name(below) != "minecraft:bedrock"
        {
            if current_layer == layer_to_place_on {
                return y;
            }
            current_layer += 1;
        }
        current = below;
        y -= 1;
    }
    i32::MAX
}
