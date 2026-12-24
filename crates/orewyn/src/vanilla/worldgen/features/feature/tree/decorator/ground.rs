//! Decorators that change the ground around the trunk.

use super::Context;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::pos::{Pos, above, off};
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

pub(super) fn alter_ground(c: &mut Context, provider: &StateProvider) {
    let blocks = c.lowest_trunk_or_root();
    let Some(first) = blocks.first() else {
        return;
    };
    let min_y = first[1];
    for pos in blocks.iter().filter(|p| p[1] == min_y) {
        circle(c, provider, off(*pos, -1, 0, -1));
        circle(c, provider, off(*pos, 2, 0, -1));
        circle(c, provider, off(*pos, -1, 0, 2));
        circle(c, provider, off(*pos, 2, 0, 2));
        for _ in 0..5 {
            let placement = c.p.random.next_int_bounded(64);
            let (xx, zz) = (placement % 8, placement / 8);
            if xx == 0 || xx == 7 || zz == 0 || zz == 7 {
                circle(c, provider, off(*pos, -3 + xx, 0, -3 + zz));
            }
        }
    }
}

fn circle(c: &mut Context, provider: &StateProvider, pos: Pos) {
    for xx in -2..=2_i32 {
        for zz in -2..=2_i32 {
            if xx.abs() != 2 || zz.abs() != 2 {
                place_at(c, provider, off(pos, xx, 0, zz));
            }
        }
    }
}

fn place_at(c: &mut Context, provider: &StateProvider, pos: Pos) {
    for dy in (-3..=2).rev() {
        let cursor = above(pos, dy);
        if let Some(state) = provider.get_optional(c.p.region, c.p.random, cursor) {
            c.set(cursor, state);
            break;
        }
        if !c.is_air(cursor) && dy < 0 {
            break;
        }
    }
}

pub(super) fn place_on_ground(
    c: &mut Context,
    tries: i32,
    radius: i32,
    height: i32,
    provider: &StateProvider,
) {
    let blocks = c.lowest_trunk_or_root();
    let Some(first) = blocks.first() else {
        return;
    };
    let min_y = first[1];
    let (mut min_x, mut max_x, mut min_z, mut max_z) = (first[0], first[0], first[2], first[2]);
    for p in blocks.iter().filter(|p| p[1] == min_y) {
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
        min_z = min_z.min(p[2]);
        max_z = max_z.max(p[2]);
    }
    let lo = [min_x - radius, min_y - height, min_z - radius];
    let hi = [max_x + radius, min_y + height, max_z + radius];
    for _ in 0..tries {
        let r = &mut *c.p.random;
        let x = r.next_int_between_inclusive(lo[0], hi[0]);
        let y = r.next_int_between_inclusive(lo[1], hi[1]);
        let z = r.next_int_between_inclusive(lo[2], hi[2]);
        attempt(c, provider, [x, y, z]);
    }
}

fn attempt(c: &mut Context, provider: &StateProvider, pos: Pos) {
    let up = above(pos, 1);
    if !(c.is_air(up) || c.p.is_block(up, "minecraft:vine")) {
        return;
    }
    if !c.p.region.has(pos[0], pos[1], pos[2], flag::SOLID_RENDER) {
        return;
    }
    if c.p
        .region
        .height(Heightmap::MotionBlockingNoLeaves, pos[0], pos[2])
        > up[1]
    {
        return;
    }
    let state = provider.get(c.p.region, c.p.random, up);
    c.set(up, state);
}
