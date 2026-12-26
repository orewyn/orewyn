//! The fancy (big oak) trunk.

use super::Trunk;
use crate::vanilla::worldgen::features::feature::tree::foliage::Attachment;
use crate::vanilla::worldgen::features::feature::tree::placer::Placer;
use crate::vanilla::worldgen::features::pos::{Pos, above, below, off};
use crate::vanilla::worldgen::math;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

struct Coords {
    attachment: Attachment,
    branch_base: i32,
}

fn floor(v: f64) -> i32 {
    math::floor(v)
}

/// The radius of the crown at a height.
fn tree_shape(height: i32, y: i32) -> f32 {
    if java::i2f(y) < java::i2f(height) * 0.3_f32 {
        return -1.0;
    }
    let radius = java::i2f(height) / 2.0;
    let adjacent = radius - java::i2f(y);
    let mut distance = (radius * radius - adjacent * adjacent).sqrt();
    if adjacent == 0.0 {
        distance = radius;
    } else if adjacent.abs() >= radius {
        return 0.0;
    }
    distance * 0.5
}

fn steps(d: Pos) -> i32 {
    d[0].abs().max(d[1].abs().max(d[2].abs()))
}

fn log_axis(start: Pos, pos: Pos) -> &'static str {
    let xdiff = (pos[0] - start[0]).abs();
    let zdiff = (pos[2] - start[2]).abs();
    let max = xdiff.max(zdiff);
    if max > 0 {
        if xdiff == max { "x" } else { "z" }
    } else {
        "y"
    }
}

/// Builds one limb.
fn make_limb(t: &Trunk, p: &mut Placer, start: Pos, end: Pos, do_place: bool) -> bool {
    if !do_place && start == end {
        return true;
    }
    let delta = off(end, -start[0], -start[1], -start[2]);
    let n = steps(delta);
    let dx = java::i2f(delta[0]) / java::i2f(n);
    let dy = java::i2f(delta[1]) / java::i2f(n);
    let dz = java::i2f(delta[2]) / java::i2f(n);
    for i in 0..=n {
        let fi = java::i2f(i);
        let pos = off(
            start,
            floor(f64::from(0.5 + fi * dx)),
            floor(f64::from(0.5 + fi * dy)),
            floor(f64::from(0.5 + fi * dz)),
        );
        if do_place {
            t.place_log(p, pos, Some(log_axis(start, pos)));
        } else if !t.is_free(p, pos) {
            return false;
        }
    }
    true
}

fn trim_branches(height: i32, local_y: i32) -> bool {
    f64::from(local_y) >= f64::from(height) * 0.2
}

// complexity: 25, from before the limit (#1446)
pub(super) fn place(t: &Trunk, p: &mut Placer, tree_height: i32, origin: Pos) -> Vec<Attachment> {
    let height = tree_height + 2;
    let trunk_height = floor(f64::from(height) * 0.618);
    Trunk::place_below(p, below(origin));
    let ratio = f64::from(height) / 13.0;
    let clusters_per_y = 1.min(floor(1.382 + ratio * ratio));
    let trunk_top = origin[1] + trunk_height;
    let mut relative_y = height - 5;
    let mut coords = vec![Coords {
        attachment: Attachment::new(above(origin, relative_y), 0, false),
        branch_base: trunk_top,
    }];
    while relative_y >= 0 {
        let shape = tree_shape(height, relative_y);
        if shape >= 0.0 {
            for _ in 0..clusters_per_y {
                let radius = f64::from(shape) * (f64::from(p.random.next_float()) + 0.328);
                let angle = f64::from(p.random.next_float() * 2.0_f32) * std::f64::consts::PI;
                let x = radius * math::strict_sin(angle) + 0.5;
                let z = radius * math::strict_cos(angle) + 0.5;
                let start = off(origin, floor(x), relative_y - 1, floor(z));
                let end = above(start, 5);
                if make_limb(t, p, start, end, false) {
                    let dx = origin[0] - start[0];
                    let dz = origin[2] - start[2];
                    let branch_height =
                        f64::from(start[1]) - f64::from(dx * dx + dz * dz).sqrt() * 0.381;
                    let branch_top = if branch_height > f64::from(trunk_top) {
                        trunk_top
                    } else {
                        java::d2i(branch_height)
                    };
                    let base = [origin[0], branch_top, origin[2]];
                    if make_limb(t, p, base, start, false) {
                        coords.push(Coords {
                            attachment: Attachment::new(start, 0, false),
                            branch_base: base[1],
                        });
                    }
                }
            }
        }
        relative_y -= 1;
    }
    make_limb(t, p, origin, above(origin, trunk_height), true);
    for c in &coords {
        let base = [origin[0], c.branch_base, origin[2]];
        if base != c.attachment.pos && trim_branches(height, c.branch_base - origin[1]) {
            make_limb(t, p, base, c.attachment.pos, true);
        }
    }
    coords
        .into_iter()
        .filter(|c| trim_branches(height, c.branch_base - origin[1]))
        .map(|c| c.attachment)
        .collect()
}
