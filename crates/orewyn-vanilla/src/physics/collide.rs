//! `Entity.collide` of vanilla: one axis after the other, y first, then the
//! larger horizontal axis last, with step-up.

use orewyn_world::physics::{Aabb, BlockReader};

use crate::physics::VanillaPhysics;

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
    /// The boxes of each block that `area` can touch. The block below counts
    /// too: a fence is one and a half blocks tall.
    pub(crate) fn around(&self, blocks: &dyn BlockReader, area: Aabb) -> Vec<Vec<Aabb>> {
        let range = |a: usize, below: i32| {
            let lo = floor(at(area.min, a) - EPSILON).saturating_sub(below);
            let hi = floor(at(area.max, a) + EPSILON);
            lo..=hi.min(lo.saturating_add(MAX_SPAN))
        };
        let mut out = Vec::new();
        for y in range(1, 1) {
            for z in range(2, 0) {
                for x in range(0, 0) {
                    let shape = blocks.block(x, y, z).map_or(&[][..], |s| self.shape(s));
                    if !shape.is_empty() {
                        let origin = [f64::from(x), f64::from(y), f64::from(z)];
                        out.push(shape.iter().map(|b| b.moved(origin)).collect());
                    }
                }
            }
        }
        out
    }

    fn boxes(&self, blocks: &dyn BlockReader, area: Aabb) -> Vec<Aabb> {
        self.around(blocks, area).concat()
    }

    /// The motion after collision, stepping up when vanilla would.
    pub(crate) fn walk(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        motion: [f64; 3],
        step: f64,
        on_ground: bool,
    ) -> [f64; 3] {
        let flat = slide(&self.boxes(blocks, body.expanded(motion)), body, motion);
        let [mx, my, mz] = motion;
        let [fx, fy, fz] = flat;
        let blocked = |wanted: f64, got: f64| (wanted - got).abs() > EPSILON;
        let lands = blocked(my, fy) && my < 0.0;
        if step <= 0.0 || !(lands || on_ground) || !(blocked(mx, fx) || blocked(mz, fz)) {
            return flat;
        }
        let base = if lands {
            body.moved([0.0, fy, 0.0])
        } else {
            body
        };
        let mut area = base.expanded([mx, step, mz]);
        if !lands {
            area = area.expanded([0.0, -1.0e-5, 0.0]);
        }
        let boxes = self.boxes(blocks, area);
        // The heights at which some box begins or ends, lowest first.
        let mut heights: Vec<f64> = boxes
            .iter()
            .flat_map(|b| [at(b.min, 1), at(b.max, 1)])
            .map(|y| y - at(base.min, 1))
            .filter(|h| *h >= 0.0 && *h <= step + EPSILON)
            .collect();
        heights.sort_by(f64::total_cmp);
        heights.dedup();
        for h in heights {
            let [x, y, z] = slide(&boxes, base, [mx, h, mz]);
            if horizontal([x, y, z]) > horizontal(flat) {
                return [x, y - (at(body.min, 1) - at(base.min, 1)), z];
            }
        }
        flat
    }
}

#[cfg(test)]
mod tests;
