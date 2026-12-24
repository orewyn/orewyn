//! `Entity.collide` of vanilla: one axis after the other, y first, then the
//! larger horizontal axis last, with step-up.

use orewyn_shared::world::physics::{Aabb, BlockReader};

use crate::vanilla::physics::VanillaPhysics;

mod context;
pub(crate) use self::context::Who;

/// The slack of vanilla's shape collision.
pub(crate) const EPSILON: f64 = 1.0e-7;

/// The most blocks along one axis that one query reads. A move is far shorter:
/// the instance refuses one that is too fast before it asks.
const MAX_SPAN: i32 = 64;

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// Clips `d`, the motion of `body` along `axis`, at the boxes.
fn clip(boxes: &[Aabb], body: &Aabb, axis: usize, mut d: f64) -> f64 {
    for shape in boxes {
        if d.abs() < EPSILON {
            return 0.0;
        }
        let overlaps = (0..3).filter(|a| *a != axis).all(|a| {
            at(body.min, a) + EPSILON < at(shape.max, a)
                && at(body.max, a) - EPSILON > at(shape.min, a)
        });
        if !overlaps {
            continue;
        }
        if d > 0.0 && at(body.max, axis) - EPSILON <= at(shape.min, axis) {
            d = d.min(at(shape.min, axis) - at(body.max, axis));
        } else if d < 0.0 && at(body.min, axis) + EPSILON >= at(shape.max, axis) {
            d = d.max(at(shape.max, axis) - at(body.min, axis));
        }
    }
    d
}

fn at([x, y, z]: [f64; 3], axis: usize) -> f64 {
    match axis {
        0 => x,
        1 => y,
        _ => z,
    }
}

fn along(axis: usize, d: f64) -> [f64; 3] {
    let mut v = [0.0; 3];
    if let Some(slot) = v.get_mut(axis) {
        *slot = d;
    }
    v
}

fn slide(boxes: &[Aabb], mut body: Aabb, motion: [f64; 3]) -> [f64; 3] {
    let [x, _, z] = motion;
    let order = if x.abs() < z.abs() {
        [1, 2, 0]
    } else {
        [1, 0, 2]
    };
    let mut done = [0.0; 3];
    for axis in order {
        let want = at(motion, axis);
        if want == 0.0 {
            continue;
        }
        let d = clip(boxes, &body, axis, want);
        body = body.moved(along(axis, d));
        if let Some(slot) = done.get_mut(axis) {
            *slot = d;
        }
    }
    done
}

fn horizontal([x, _, z]: [f64; 3]) -> f64 {
    x.mul_add(x, z * z)
}

impl VanillaPhysics {
    /// The boxes of each block that `area` can touch, with the block. The block
    /// below counts too: a fence is one and a half blocks tall.
    pub(crate) fn around(
        &self,
        blocks: &dyn BlockReader,
        area: Aabb,
        who: Option<Who>,
    ) -> Vec<([i32; 3], Vec<Aabb>)> {
        let range = |a: usize, below: i32| {
            let lo = floor(at(area.min, a) - EPSILON).saturating_sub(below);
            let hi = floor(at(area.max, a) + EPSILON);
            lo..=hi.min(lo.saturating_add(MAX_SPAN))
        };
        let mut out = Vec::new();
        for y in range(1, 1) {
            for z in range(2, 0) {
                for x in range(0, 0) {
                    let Some(state) = blocks.block(x, y, z) else {
                        continue;
                    };
                    let shape = self.shape_for(state, y, who);
                    if !shape.is_empty() {
                        let origin = [f64::from(x), f64::from(y), f64::from(z)];
                        let moved = shape.iter().map(|b| b.moved(origin)).collect();
                        out.push(([x, y, z], moved));
                    }
                }
            }
        }
        out
    }

    /// Whether no block shape shares volume with `body`.
    pub(crate) fn no_collision(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        who: Option<Who>,
    ) -> bool {
        self.around(blocks, body, who)
            .iter()
            .all(|(_, block)| !block.iter().any(|b| b.intersects(&body)))
    }

    /// The motion after collision, stepping up when vanilla would.
    pub(crate) fn walk(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        motion: [f64; 3],
        step: f32,
        (on_ground, who): (bool, Option<Who>),
    ) -> [f64; 3] {
        let boxes = |area| {
            let found = self.around(blocks, area, who);
            found.into_iter().map(|(_, b)| b).collect::<Vec<_>>()
        };
        let near = boxes(body.expanded(motion)).concat();
        let flat = slide(&near, body, motion);
        let [mx, my, mz] = motion;
        let [fx, fy, fz] = flat;
        // Vanilla compares these exactly.
        let same = |a: f64, b: f64| a.to_bits() == b.to_bits();
        let lands = !same(my, fy) && my < 0.0;
        if step <= 0.0 || !(lands || on_ground) || (same(mx, fx) && same(mz, fz)) {
            return flat;
        }
        let base = if lands {
            body.moved([0.0, fy, 0.0])
        } else {
            body
        };
        let mut area = base.expanded([mx, f64::from(step), mz]);
        if !lands {
            area = area.expanded([0.0, -f64::from(1.0e-5_f32), 0.0]);
        }
        let shapes = boxes(area);
        let heights = step_heights(&shapes, at(base.min, 1), step, fy);
        let all = shapes.concat();
        for h in heights {
            let [x, y, z] = slide(&all, base, [mx, f64::from(h), mz]);
            if horizontal([x, y, z]) > horizontal(flat) {
                return [x, y - (at(body.min, 1) - at(base.min, 1)), z];
            }
        }
        flat
    }
}

/// The heights to try to step up to, lowest first: where a box of a block
/// begins or ends, in the `f32` of vanilla.
#[expect(
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "vanilla compares floats"
)]
fn step_heights(shapes: &[Vec<Aabb>], feet: f64, step: f32, fallen: f64) -> Vec<f32> {
    let mut heights = Vec::new();
    for shape in shapes {
        let mut ys: Vec<f64> = shape
            .iter()
            .flat_map(|b| [at(b.min, 1), at(b.max, 1)])
            .collect();
        ys.sort_by(f64::total_cmp);
        for y in ys {
            let h = (y - feet) as f32;
            if h < 0.0 || h == fallen as f32 {
                continue;
            }
            if h > step {
                break;
            }
            heights.push(h);
        }
    }
    heights.sort_by(f32::total_cmp);
    heights.dedup();
    heights
}

#[cfg(test)]
mod tests;
