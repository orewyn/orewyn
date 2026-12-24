//! Straight, giant and mega jungle trunks.

use super::Trunk;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, above, below, off};
use crate::vanilla::worldgen::features::provider::IntProvider;
use crate::vanilla::worldgen::math;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

pub(super) fn place(
    t: &Trunk,
    p: &mut Placer,
    width: &IntProvider,
    tree_height: i32,
    origin: Pos,
) -> Vec<Attachment> {
    let w = width.sample(p.random);
    let nw = (w - 1) / 2;
    let se = w / 2;
    let corner_nw = off(origin, -nw, 0, -nw);
    let corner_se = off(origin, se, 0, se);
    // BlockPos.betweenClosed iterates x fastest, then y, then z.
    let cells = || {
        (corner_nw[2]..=corner_se[2])
            .flat_map(move |z| (corner_nw[0]..=corner_se[0]).map(move |x| [x, corner_nw[1], z]))
    };
    for pos in cells() {
        Trunk::place_below(p, below(pos));
    }
    for y in 0..tree_height {
        for pos in cells() {
            t.place_log(p, above(pos, y), None);
        }
    }
    vec![Attachment::sized(above(corner_nw, tree_height), 0, w, w)]
}

fn place_with_offset(t: &Trunk, p: &mut Placer, origin: Pos, x: i32, y: i32, z: i32) {
    t.place_log_if_free(p, off(origin, x, y, z));
}

pub(super) fn giant(t: &Trunk, p: &mut Placer, tree_height: i32, origin: Pos) -> Vec<Attachment> {
    let b = below(origin);
    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        Trunk::place_below(p, off(b, dx, 0, dz));
    }
    for hh in 0..tree_height {
        place_with_offset(t, p, origin, 0, hh, 0);
        if hh < tree_height - 1 {
            place_with_offset(t, p, origin, 1, hh, 0);
            place_with_offset(t, p, origin, 1, hh, 1);
            place_with_offset(t, p, origin, 0, hh, 1);
        }
    }
    vec![Attachment::new(above(origin, tree_height), 0, true)]
}

pub(super) fn mega_jungle(
    t: &Trunk,
    p: &mut Placer,
    tree_height: i32,
    origin: Pos,
) -> Vec<Attachment> {
    let mut attachments = giant(t, p, tree_height, origin);
    let mut branch_height = tree_height - 2 - p.random.next_int_bounded(4);
    while branch_height > tree_height / 2 {
        let angle = p.random.next_float() * (std::f32::consts::PI * 2.0);
        let (mut bx, mut bz) = (0, 0);
        for b in 0..5 {
            bx = java::f2i(1.5_f32 + math::cos(f64::from(angle)) * java::i2f(b));
            bz = java::f2i(1.5_f32 + math::sin(f64::from(angle)) * java::i2f(b));
            t.place_log(p, off(origin, bx, branch_height - 3 + b / 2, bz), None);
        }
        attachments.push(Attachment::new(
            off(origin, bx, branch_height, bz),
            -2,
            false,
        ));
        branch_height -= 2 + p.random.next_int_bounded(4);
    }
    attachments
}
