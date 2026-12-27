//! The poplar foliage placer.

use super::shapes::Args;
use super::try_place_leaf;
use crate::vanilla::worldgen::features::feature::tree::placer::{Kind, Placer};
use crate::vanilla::worldgen::features::pos::{Pos, above, off};
use crate::vanilla::worldgen::random::RandomSource;

struct Row {
    foliage_height: i32,
    flip: bool,
    hole_chance: f32,
}

fn partial(h: i32, y: i32) -> bool {
    h - 1 == y || h - 2 == y
}

fn small_corner(flip: bool, dx: i32, dz: i32) -> bool {
    if flip {
        (dx > 0 && dz > 0) || (dz < 0 && dx < 0)
    } else {
        (dx > 0 && dz < 0) || (dz > 0 && dx < 0)
    }
}

fn corner_cut(dx: i32, dz: i32, r: i32, partial: bool, flip: bool) -> i32 {
    if small_corner(flip, dx, dz) {
        r - 1
    } else if partial {
        r + 1
    } else {
        r
    }
}

fn within(r: i32, adx: i32, adz: i32, cut: i32, extra: i32) -> bool {
    adx + adz <= r * 2 - (cut + extra)
}

fn row(p: &mut Placer, origin: Pos, r: i32, y: i32, dt: bool, w: &Row) {
    let extra = i32::from(dt);
    for dx in -r..=r + extra {
        for dz in -r..=r + extra {
            let part = partial(w.foliage_height, y);
            let cut = corner_cut(dx, dz, r, part, w.flip);
            let (adx, adz) = (dx.abs(), dz.abs());
            let edge = adx == r || adz == r;
            let skip = if part && edge {
                true
            } else {
                let more = i32::from(p.random.next_float() <= w.hole_chance);
                !within(r, adx, adz, cut, more)
            };
            if !skip {
                try_place_leaf(p, off(origin, dx, y, dz));
            }
        }
    }
}

fn replace_with_log(p: &mut Placer, origin: Pos, r: i32, y: i32, dt: bool, w: &Row) {
    let extra = i32::from(dt);
    for dx in -r..=r + extra {
        for dz in -r..=r + extra {
            let (adx, adz) = (dx.abs(), dz.abs());
            let cut = corner_cut(dx, dz, r, partial(w.foliage_height, y), w.flip);
            if within(r, adx, adz, cut, 2)
                && ((adz == 0 && r - adx >= 4) || (adx == 0 && r - adz >= 4))
            {
                let pos = off(origin, dx, y, dz);
                try_place_log(p, pos, if adz == 0 { "x" } else { "z" });
            }
        }
    }
}

fn try_place_log(p: &mut Placer, pos: Pos, axis: &str) {
    let providers = p.providers;
    let Some(foliage) = &providers.foliage else {
        return;
    };
    let leaf = foliage.get(p.region, p.random, pos);
    if p.get(pos) == leaf {
        let log = providers.trunk.get(p.region, p.random, pos);
        let log = p.with(log, "axis", axis);
        p.put(Kind::Foliage, pos, log);
    }
}

pub(super) fn create(p: &mut Placer, a: &Args, hole_chance: f32) {
    let dt = a.att.double_trunk();
    let fp = above(a.att.pos, a.offset);
    let cr = a.leaf_radius + a.att.radius_offset - 1;
    let flip = p.random.next_boolean();
    let h = a.foliage_height + a.att.height_offset;
    let w = Row {
        foliage_height: h,
        flip,
        hole_chance,
    };
    row(p, fp, cr - 2, h - 1, dt, &w);
    row(p, fp, cr - 1, h - 2, dt, &w);
    row(p, fp, cr - 1, h - 3, dt, &w);
    for y in (1..=h - 4).rev() {
        row(p, fp, cr, y, dt, &w);
    }
    replace_with_log(p, fp, cr, h - 4, dt, &w);
    row(p, fp, cr - 1, 0, dt, &w);
    row(p, fp, (cr - 2).clamp(1, 2), -1, dt, &w);
}
