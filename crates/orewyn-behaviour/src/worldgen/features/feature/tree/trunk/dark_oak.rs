//! The dark oak trunk.

use super::Trunk;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, below, off};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::random::RandomSource;

pub(super) fn place(t: &Trunk, p: &mut Placer, tree_height: i32, origin: Pos) -> Vec<Attachment> {
    let mut attachments = Vec::new();
    let b = below(origin);
    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        Trunk::place_below(p, off(b, dx, 0, dz));
    }
    let lean = Dir::random_horizontal(p.random);
    let lean_height = tree_height - p.random.next_int_bounded(4);
    let mut lean_steps = 2 - p.random.next_int_bounded(3);
    let [x, y, z] = origin;
    let (mut tx, mut tz) = (x, z);
    let ey = y + tree_height - 1;
    let step = lean.step();
    for dy in 0..tree_height {
        if dy >= lean_height && lean_steps > 0 {
            tx += step[0];
            tz += step[2];
            lean_steps -= 1;
        }
        let pos = [tx, y + dy, tz];
        if p.is_air_or_leaves(pos) {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                t.place_log(p, off(pos, dx, 0, dz), None);
            }
        }
    }
    attachments.push(Attachment::new([tx, ey, tz], 0, true));
    hanging_logs(t, p, [x, z], ey, &mut attachments);
    attachments
}

/// Short logs hanging at random around the two by two trunk at `[x, z]`, each with its leaves.
fn hanging_logs(
    t: &Trunk,
    p: &mut Placer,
    [x, z]: [i32; 2],
    ey: i32,
    attachments: &mut Vec<Attachment>,
) {
    for ox in -1..=2 {
        for oz in -1..=2 {
            if (0..=1).contains(&ox) && (0..=1).contains(&oz) {
                continue;
            }
            if p.random.next_int_bounded(3) > 0 {
                continue;
            }
            let length = p.random.next_int_bounded(3) + 2;
            for branch_y in 0..length {
                t.place_log(p, [x + ox, ey - branch_y - 1, z + oz], None);
            }
            attachments.push(Attachment::new([x + ox, ey, z + oz], 0, false));
        }
    }
}
