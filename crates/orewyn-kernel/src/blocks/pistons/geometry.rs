//! Boxes along a direction.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::physics::Aabb;

/// The axis and the sign of a direction.
pub(super) const fn step(side: Side) -> (usize, f64) {
    match side {
        Side::Down => (1, -1.0),
        Side::Up => (1, 1.0),
        Side::North => (2, -1.0),
        Side::South => (2, 1.0),
        Side::West => (0, -1.0),
        Side::East => (0, 1.0),
    }
}

/// `amount` along a direction.
pub(super) fn along(side: Side, amount: f64) -> [f64; 3] {
    let (axis, sign) = step(side);
    let mut out = [0.0; 3];
    if let Some(v) = out.get_mut(axis) {
        *v = sign * amount;
    }
    out
}

pub(super) fn at(corner: [f64; 3], axis: usize) -> f64 {
    corner.get(axis).copied().unwrap_or_default()
}

/// The slab that the face of `area` sweeps when it goes `amount` towards `side`.
pub(super) fn swept(mut area: Aabb, side: Side, amount: f64) -> Aabb {
    let (axis, sign) = step(side);
    let face = if sign > 0.0 {
        at(area.max, axis)
    } else {
        at(area.min, axis) - amount
    };
    if let (Some(low), Some(high)) = (area.min.get_mut(axis), area.max.get_mut(axis)) {
        (*low, *high) = (face, face + amount);
    }
    area
}

/// How far a body in `body` is from being out of `area` towards `side`.
pub(super) fn out_of(area: Aabb, side: Side, body: Aabb) -> f64 {
    let (axis, sign) = step(side);
    if sign > 0.0 {
        at(area.max, axis) - at(body.min, axis)
    } else {
        at(body.max, axis) - at(area.min, axis)
    }
}
