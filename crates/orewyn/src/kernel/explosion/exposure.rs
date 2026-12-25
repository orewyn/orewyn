//! How much of a box an explosion sees: vanilla's `getSeenPercent`.

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::{Aabb, Physics};

/// Whether the segment from `from` to `to` meets `b` before it ends: one that only ends on
/// a face of `b` does not, as in vanilla's `AABB.clip`. A creeper explodes right on the top
/// face of the floor that it stands on.
fn meets(b: &Aabb, from: [f64; 3], to: [f64; 3]) -> bool {
    let mut span = (0.0_f64, 1.0_f64);
    for a in 0..3 {
        let along = to[a] - from[a];
        if along.abs() < 1.0e-12 {
            if from[a] < b.min[a] || from[a] > b.max[a] {
                return false;
            }
            continue;
        }
        let (near, far) = ((b.min[a] - from[a]) / along, (b.max[a] - from[a]) / along);
        span = (span.0.max(near.min(far)), span.1.min(near.max(far)));
    }
    span.0 <= span.1 && span.0 < 1.0
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// Whether no collision box lies between the two points.
fn clear(view: &dyn BlockView, physics: &dyn Physics, from: [f64; 3], to: [f64; 3]) -> bool {
    let cell: [i32; 3] = from.map(floor);
    let end: [i32; 3] = to.map(floor);
    let step: [i32; 3] = std::array::from_fn(|a| (end[a] - cell[a]).signum());
    let along: [f64; 3] = std::array::from_fn(|a| to[a] - from[a]);
    // The part of the segment at which it crosses into the next cell, along each axis.
    let mut next: [f64; 3] = std::array::from_fn(|a| {
        let edge = f64::from(cell[a] + i32::from(step[a] > 0));
        if step[a] == 0 {
            f64::INFINITY
        } else {
            (edge - from[a]) / along[a]
        }
    });
    let mut cell = cell;
    loop {
        let hit = view.state(cell).is_some_and(|state| {
            let origin = cell.map(f64::from);
            physics.boxes(state).iter().any(|b| {
                let placed = Aabb {
                    min: std::array::from_fn(|a| b.min[a] + origin[a]),
                    max: std::array::from_fn(|a| b.max[a] + origin[a]),
                };
                meets(&placed, from, to)
            })
        });
        if hit {
            return false;
        }
        let axis = (1..3).fold(0, |best, a| if next[a] < next[best] { a } else { best });
        if next[axis] > 1.0 {
            return true;
        }
        cell[axis] += step[axis];
        next[axis] += 1.0 / along[axis].abs();
    }
}

/// The part of the points of `body` that `center` is seen from.
pub(super) fn seen(
    view: &dyn BlockView,
    physics: &dyn Physics,
    center: [f64; 3],
    body: Aabb,
) -> f32 {
    let size: [f64; 3] = std::array::from_fn(|a| body.max[a] - body.min[a]);
    let step = size.map(|s| 1.0 / (s * 2.0 + 1.0));
    // Vanilla shifts the points along x and z to the middle.
    let shift = step.map(|s| (1.0 - (1.0 / s).floor() * s) / 2.0);
    if step.iter().any(|&s| s < 0.0) {
        return 0.0;
    }
    let (mut open, mut all) = (0_u16, 0_u16);
    let mut at = [0.0_f64; 3];
    while at[0] <= 1.0 {
        at[1] = 0.0;
        while at[1] <= 1.0 {
            at[2] = 0.0;
            while at[2] <= 1.0 {
                let mut point: [f64; 3] = std::array::from_fn(|a| body.min[a] + at[a] * size[a]);
                point[0] += shift[0];
                point[2] += shift[2];
                open += u16::from(clear(view, physics, point, center));
                all += 1;
                at[2] += step[2];
            }
            at[1] += step[1];
        }
        at[0] += step[0];
    }
    if all == 0 {
        return 0.0;
    }
    f32::from(open) / f32::from(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_that_ends_on_a_box_does_not_meet_it() {
        let floor = Aabb {
            min: [0.0, 62.0, 0.0],
            max: [1.0, 63.0, 1.0],
        };
        assert!(!meets(&floor, [0.5, 64.5, 0.5], [0.5, 63.0, 0.5]));
        assert!(meets(&floor, [0.5, 64.5, 0.5], [0.5, 62.9, 0.5]));
    }
}
