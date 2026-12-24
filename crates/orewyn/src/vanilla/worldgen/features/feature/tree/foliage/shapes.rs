//! The foliage placers that stack rows of leaves.

use super::{Attachment, Foliage, Shape, leaves_row, try_place_leaf};
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, above, off};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// The arguments of `createFoliage`.
pub(super) struct Args {
    pub att: Attachment,
    pub foliage_height: i32,
    pub leaf_radius: i32,
    pub offset: i32,
}

/// `shouldSkipLocation(random, dx, y, dz, currentRadius, doubleTrunk)` with absolute offsets.
fn skip(
    shape: &Shape,
    r: &mut WorldgenRandom,
    dx: i32,
    y: i32,
    dz: i32,
    cr: i32,
    dt: bool,
) -> bool {
    match shape {
        Shape::Blob(_) => dx == cr && dz == cr && (r.next_int_bounded(2) == 0 || y == 0),
        Shape::Bush(_) => dx == cr && dz == cr && r.next_int_bounded(2) == 0,
        Shape::Acacia => {
            if y == 0 {
                (dx > 1 || dz > 1) && dx != 0 && dz != 0
            } else {
                dx == cr && dz == cr && cr > 0
            }
        }
        Shape::Fancy(_) => {
            let (fx, fz) = (java::i2f(dx) + 0.5, java::i2f(dz) + 0.5);
            fx * fx + fz * fz > java::i2f(cr * cr)
        }
        Shape::Pine(_) | Shape::Spruce(_) => dx == cr && dz == cr && cr > 0,
        Shape::MegaPine(_) | Shape::MegaJungle(_) => dx + dz >= 7 || dx * dx + dz * dz > cr * cr,
        Shape::DarkOak => {
            if y == -1 && !dt {
                dx == cr && dz == cr
            } else {
                y == 1 && dx + dz > cr * 2 - 2
            }
        }
        Shape::RandomSpread(..) | Shape::Cherry(_) | Shape::Poplar(..) => false,
    }
}

/// `shouldSkipLocationSigned`.
fn skip_signed(
    shape: &Shape,
    r: &mut WorldgenRandom,
    dx: i32,
    y: i32,
    dz: i32,
    cr: i32,
    dt: bool,
) -> bool {
    if matches!(shape, Shape::DarkOak)
        && y == 0
        && dt
        && (dx == -cr || dx >= cr)
        && (dz == -cr || dz >= cr)
    {
        return true;
    }
    let (mx, mz) = if dt {
        (dx.abs().min((dx - 1).abs()), dz.abs().min((dz - 1).abs()))
    } else {
        (dx.abs(), dz.abs())
    };
    skip(shape, r, mx, y, mz, cr, dt)
}

/// `placeLeavesRow` of a placer.
pub(super) fn row(f: &Foliage, p: &mut Placer, origin: Pos, cr: i32, y: i32, dt: bool) {
    leaves_row(p, origin, cr, y, dt, |r, dx, y, dz| {
        skip_signed(&f.shape, r, dx, y, dz, cr, dt)
    });
}

pub(super) fn create(f: &Foliage, p: &mut Placer, a: &Args) {
    let att = &a.att;
    let dt = att.double_trunk();
    let pos = att.pos;
    let h = a.foliage_height + att.height_offset;
    let (lr, ro, offset) = (a.leaf_radius, att.radius_offset, a.offset);
    match &f.shape {
        Shape::Blob(_) => {
            for yo in (offset - h..=offset).rev() {
                row(f, p, pos, 0.max(lr + ro - 1 - yo / 2), yo, dt);
            }
        }
        Shape::Bush(_) => {
            for yo in (offset - h..=offset).rev() {
                row(f, p, pos, lr + ro - 1 - yo, yo, dt);
            }
        }
        Shape::Acacia => {
            let fp = above(pos, offset);
            row(f, p, fp, lr + ro, -1 - h, dt);
            row(f, p, fp, lr - 1, -h, dt);
            row(f, p, fp, lr + ro - 1, 0, dt);
        }
        Shape::Fancy(_) => {
            for yo in (offset - a.foliage_height..=offset).rev() {
                let end = yo != offset && yo != offset - a.foliage_height;
                row(f, p, pos, lr + i32::from(end), yo, dt);
            }
        }
        Shape::Pine(_) => pine(f, p, a, h),
        Shape::Spruce(_) => spruce(f, p, a, h),
        Shape::MegaPine(_) => mega_pine(f, p, a, h),
        Shape::DarkOak => dark_oak(f, p, a, dt),
        Shape::MegaJungle(_) => {
            let leaf_height = if dt {
                a.foliage_height
            } else {
                1 + p.random.next_int_bounded(2)
            } + att.height_offset;
            for yo in (offset - leaf_height..=offset).rev() {
                row(f, p, pos, lr + ro + 1 - yo, yo, dt);
            }
        }
        Shape::RandomSpread(_, attempts) => {
            for _ in 0..*attempts {
                let r = &mut *p.random;
                let dx = r.next_int_bounded(lr) - r.next_int_bounded(lr);
                let dy =
                    r.next_int_bounded(a.foliage_height) - r.next_int_bounded(a.foliage_height);
                let dz = r.next_int_bounded(lr) - r.next_int_bounded(lr);
                try_place_leaf(p, off(pos, dx, dy, dz));
            }
        }
        Shape::Cherry(_) | Shape::Poplar(..) => {}
    }
}

fn pine(f: &Foliage, p: &mut Placer, a: &Args, h: i32) {
    let mut cr = 0;
    for yo in (a.offset - h..=a.offset).rev() {
        row(f, p, a.att.pos, cr, yo, a.att.double_trunk());
        if cr >= 1 && yo == a.offset - h + 1 {
            cr -= 1;
        } else if cr < a.leaf_radius + a.att.radius_offset {
            cr += 1;
        }
    }
}

fn spruce(f: &Foliage, p: &mut Placer, a: &Args, h: i32) {
    let mut cr = p.random.next_int_bounded(2);
    let (mut max, mut min) = (1, 0);
    for yo in (-h..=a.offset).rev() {
        row(f, p, a.att.pos, cr, yo, a.att.double_trunk());
        if cr >= max {
            cr = min;
            min = 1;
            max = (max + 1).min(a.leaf_radius + a.att.radius_offset);
        } else {
            cr += 1;
        }
    }
}

fn mega_pine(f: &Foliage, p: &mut Placer, a: &Args, h: i32) {
    let pos = a.att.pos;
    let mut prev = 0;
    for yy in pos[1] - h + a.offset..=pos[1] + a.offset {
        let yo = pos[1] - yy;
        let smooth = a.leaf_radius
            + a.att.radius_offset
            + crate::vanilla::worldgen::math::floor(f64::from(
                java::i2f(yo) / java::i2f(h) * 3.5_f32,
            ));
        let jagged = if yo > 0 && smooth == prev && (yy & 1) == 0 {
            smooth + 1
        } else {
            smooth
        };
        row(f, p, [pos[0], yy, pos[2]], jagged, 0, a.att.double_trunk());
        prev = smooth;
    }
}

fn dark_oak(f: &Foliage, p: &mut Placer, a: &Args, dt: bool) {
    let pos = above(a.att.pos, a.offset);
    let lr = a.leaf_radius;
    if dt {
        row(f, p, pos, lr + 2, -1, dt);
        row(f, p, pos, lr + 3, 0, dt);
        row(f, p, pos, lr + 2, 1, dt);
        if p.random.next_boolean() {
            row(f, p, pos, lr, 2, dt);
        }
    } else {
        row(f, p, pos, lr + 2, -1, dt);
        row(f, p, pos, lr + 1, 0, dt);
    }
}
