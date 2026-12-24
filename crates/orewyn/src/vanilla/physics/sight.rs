//! Whether a straight line meets a collision shape, as vanilla's `Level.clip` with
//! `ClipContext.Block.COLLIDER` and no fluids: the blocks that the line runs through are
//! looked at one by one, and the shape of each is tested whole, also where it reaches out
//! of its block.
//!
//! `ponytail:` the shape of a state at the origin of its block, so scaffolding, powder
//! snow and the offset of bamboo are not what they are to one entity at one place.

use orewyn_shared::world::physics::{Aabb, BlockReader};

use super::Shapes;

/// Whether the line from `from` to `to` meets the shape of a block.
pub(super) fn clips(
    shapes: &Shapes,
    blocks: &dyn BlockReader,
    from: [f64; 3],
    to: [f64; 3],
) -> bool {
    walk(from, to, |cell| {
        let [x, y, z] = cell;
        blocks.block(x, y, z).is_some_and(|state| {
            let origin = cell.map(f64::from);
            shapes
                .of(state)
                .iter()
                .any(|part| meets(part, origin, from, to))
        })
    })
}

/// Whether the segment enters the box at `origin`.
fn meets(part: &Aabb, origin: [f64; 3], from: [f64; 3], to: [f64; 3]) -> bool {
    let (mut near, mut far) = (0.0_f64, 1.0_f64);
    for axis in 0..3 {
        let (low, high) = (origin[axis] + part.min[axis], origin[axis] + part.max[axis]);
        let step = to[axis] - from[axis];
        if step.abs() < 1.0e-12 {
            if from[axis] <= low || from[axis] >= high {
                return false;
            }
            continue;
        }
        let (a, b) = ((low - from[axis]) / step, (high - from[axis]) / step);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near < far
}

/// Calls `hit` for each block that the segment runs through, from its start, until one
/// answers yes. Returns whether one did.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a floored block coordinate; saturates"
)]
fn walk(from: [f64; 3], to: [f64; 3], mut hit: impl FnMut([i32; 3]) -> bool) -> bool {
    if !from.iter().chain(&to).all(|v| v.is_finite()) {
        return false;
    }
    let mut cell = from.map(|v| v.floor() as i32);
    let end = to.map(|v| v.floor() as i32);
    let mut step = [0; 3];
    // How far along the line the next face of each axis is, and how far apart they are.
    let (mut next, mut every) = ([f64::INFINITY; 3], [f64::INFINITY; 3]);
    for axis in 0..3 {
        let run = to[axis] - from[axis];
        if run != 0.0 {
            step[axis] = if run > 0.0 { 1 } else { -1 };
            every[axis] = 1.0 / run.abs();
            let into = from[axis] - from[axis].floor();
            let left = if run > 0.0 { 1.0 - into } else { into };
            next[axis] = left * every[axis];
        }
    }
    // A bound for a line whose faces rounding would have it miss.
    let most: u32 = (0..3).map(|a| cell[a].abs_diff(end[a])).sum();
    for _ in 0..=most {
        if hit(cell) {
            return true;
        }
        let axis = if next[0] < next[1] && next[0] < next[2] {
            0
        } else if next[1] < next[2] {
            1
        } else {
            2
        };
        if next[axis] > 1.0 {
            break;
        }
        next[axis] += every[axis];
        cell[axis] = cell[axis].saturating_add(step[axis]);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visited(from: [f64; 3], to: [f64; 3]) -> Vec<[i32; 3]> {
        let mut cells = Vec::new();
        walk(from, to, |c| {
            cells.push(c);
            false
        });
        cells
    }

    #[test]
    fn a_line_visits_each_block_that_it_runs_through() {
        let along = visited([0.5, 0.5, 0.5], [2.5, 0.5, 0.5]);
        assert_eq!(along, [[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
        let back = visited([0.5, 0.5, 0.5], [-0.5, 1.5, 0.5]);
        assert_eq!(back.first(), Some(&[0, 0, 0]));
        assert_eq!(back.last(), Some(&[-1, 1, 0]));
        assert_eq!(visited([0.5; 3], [0.5; 3]), [[0, 0, 0]]);
    }

    #[test]
    fn a_line_far_outside_the_world_ends() {
        assert!(!visited([3.0e9, 0.5, 0.5], [3.0e9 + 8.0, 0.5, 0.5]).is_empty());
    }

    #[test]
    fn a_line_meets_a_box_only_when_it_enters_it() {
        let slab = Aabb {
            min: [0.0; 3],
            max: [1.0, 0.5, 1.0],
        };
        let at = [1.0, 0.0, 0.0];
        assert!(meets(&slab, at, [0.0, 0.25, 0.5], [3.0, 0.25, 0.5]));
        assert!(!meets(&slab, at, [0.0, 0.75, 0.5], [3.0, 0.75, 0.5]));
        assert!(!meets(&slab, at, [0.0, 0.25, 0.5], [0.5, 0.25, 0.5]));
    }
}
