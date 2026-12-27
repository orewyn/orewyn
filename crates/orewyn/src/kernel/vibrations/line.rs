//! The blocks that a straight line passes through, and whether they stop a vibration.

use orewyn_shared::world::behaviour::Pos;

/// Vanilla tries from points this far off the centre of the source, one for each face.
const NUDGE: f64 = 1.0e-5;

#[expect(
    clippy::cast_possible_truncation,
    reason = "a position in a world is far inside i32"
)]
pub(super) fn block_of(at: [f64; 3]) -> Pos {
    at.map(|v| v.floor() as i32)
}

/// Whether `hit` says yes to a block that the line from `from` to `to` passes through.
fn blocked(from: [f64; 3], to: [f64; 3], hit: &impl Fn(Pos) -> bool) -> bool {
    let mut cell = block_of(from);
    let end = block_of(to);
    let step: [i32; 3] = std::array::from_fn(|i| if to[i] < from[i] { -1 } else { 1 });
    // How far along the line, from 0 to 1, the next face on each axis is.
    let per: [f64; 3] = std::array::from_fn(|i| {
        let span = (to[i] - from[i]).abs();
        if span > 0.0 {
            1.0 / span
        } else {
            f64::INFINITY
        }
    });
    let mut next: [f64; 3] = std::array::from_fn(|i| {
        if per[i].is_infinite() {
            return f64::INFINITY;
        }
        let face = f64::from(cell[i]) + f64::from(step[i].max(0));
        (face - from[i]).abs() * per[i]
    });
    loop {
        if hit(cell) {
            return true;
        }
        let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]));
        let Some(axis) = axis.filter(|&a| cell != end && next[a] <= 1.0) else {
            return false;
        };
        cell[axis] += step[axis];
        next[axis] += per[axis];
    }
}

/// Whether blocks that `occludes` stand between two points, as vanilla tells: from every
/// one of six points by the source, the line to the listener meets one.
pub(super) fn occluded(from: [f64; 3], to: [f64; 3], occludes: impl Fn(Pos) -> bool) -> bool {
    let centre = |at: [f64; 3]| at.map(|v| v.floor() + 0.5);
    let (from, to) = (centre(from), centre(to));
    (0..6).all(|face| {
        let mut start = from;
        start[face / 2] += if face % 2 == 0 { NUDGE } else { -NUDGE };
        blocked(start, to, &occludes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_between_stops_a_vibration_and_one_beside_does_not() {
        let from = [0.5, 0.5, 0.5];
        let to = [6.5, 0.5, 0.5];
        assert!(occluded(from, to, |[x, ..]| x == 3));
        assert!(!occluded(from, to, |[x, y, _]| x == 3 && y == 1));
        assert!(!occluded(from, from, |_| false));
        // A diagonal passes through the blocks on its way.
        assert!(occluded([0.5; 3], [-4.5, 4.5, -4.5], |[_, y, _]| y == 2));
    }
}
