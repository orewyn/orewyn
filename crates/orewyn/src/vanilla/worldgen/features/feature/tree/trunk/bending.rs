//! The bending and the forking trunk.

use super::Trunk;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, below, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::IntProvider;
use crate::vanilla::worldgen::random::RandomSource;

pub(super) fn bending(
    t: &Trunk,
    p: &mut Placer,
    min_height_for_leaves: i32,
    bend_length: &IntProvider,
    tree_height: i32,
    origin: Pos,
) -> Vec<Attachment> {
    let direction = Dir::random_horizontal(p.random);
    let log_height = tree_height - 1;
    let mut pos = origin;
    Trunk::place_below(p, below(pos));
    let mut points = Vec::new();
    for i in 0..=log_height {
        if i + 1 >= log_height + p.random.next_int_bounded(2) {
            pos = rel(pos, direction, 1);
        }
        if p.valid_tree_pos(pos) {
            t.place_log(p, pos, None);
        }
        if i >= min_height_for_leaves {
            points.push(Attachment::new(pos, 0, false));
        }
        pos = rel(pos, Dir::Up, 1);
    }
    let length = bend_length.sample(p.random);
    for _ in 0..=length {
        if p.valid_tree_pos(pos) {
            t.place_log(p, pos, None);
        }
        points.push(Attachment::new(pos, 0, false));
        pos = rel(pos, direction, 1);
    }
    points
}

pub(super) fn forking(t: &Trunk, p: &mut Placer, tree_height: i32, origin: Pos) -> Vec<Attachment> {
    Trunk::place_below(p, below(origin));
    let mut attachments = Vec::new();
    let lean = Dir::random_horizontal(p.random);
    let lean_height = tree_height - p.random.next_int_bounded(4) - 1;
    let mut lean_steps = 3 - p.random.next_int_bounded(3);
    let (mut tx, mut tz) = (origin[0], origin[2]);
    let mut ey: Option<i32> = None;
    let step = lean.step();
    for yo in 0..tree_height {
        let yy = origin[1] + yo;
        if yo >= lean_height && lean_steps > 0 {
            tx += step[0];
            tz += step[2];
            lean_steps -= 1;
        }
        if t.place_log(p, [tx, yy, tz], None) {
            ey = Some(yy + 1);
        }
    }
    if let Some(e) = ey {
        attachments.push(Attachment::new([tx, e, tz], 1, false));
    }
    tx = origin[0];
    tz = origin[2];
    let branch_dir = Dir::random_horizontal(p.random);
    if branch_dir != lean {
        let branch_pos = lean_height - p.random.next_int_bounded(2) - 1;
        let mut branch_steps = 1 + p.random.next_int_bounded(3);
        ey = None;
        let bstep = branch_dir.step();
        let mut yo = branch_pos;
        while yo < tree_height && branch_steps > 0 {
            if yo >= 1 {
                let yy = origin[1] + yo;
                tx += bstep[0];
                tz += bstep[2];
                if t.place_log(p, [tx, yy, tz], None) {
                    ey = Some(yy + 1);
                }
            }
            yo += 1;
            branch_steps -= 1;
        }
        if let Some(e) = ey {
            attachments.push(Attachment::new([tx, e, tz], 0, false));
        }
    }
    attachments
}
