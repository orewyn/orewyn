//! What a player looks at, as vanilla's `getPlayerPOVHitResult` finds it: the first block on the
//! line from the eyes, or the first fluid source too.

// ponytail: the collision shapes stand for the outline shapes, which the data report does not
// have, and a block without a collision box counts as a whole cube.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::physics::Aabb;

use super::{Fluid, HORIZONTAL};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The height of the surface of a source.
const SOURCE_HEIGHT: f64 = 8.0 / 9.0;

/// The block that the ray from `eyes` hits within `reach`, and the side that it enters by.
pub(crate) fn hit(
    w: &World<'_>,
    eyes: [f64; 3],
    (yaw, pitch): (f32, f32),
    reach: f64,
    sources: bool,
) -> Option<(Pos, Side)> {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let along = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let mut cell = eyes.map(floor);
    // Each step goes into the next cell that the ray enters.
    loop {
        if let Some(side) = enters(w, cell, eyes, along, reach, sources) {
            return Some((cell, side));
        }
        let (axis, at) = (0..3)
            .filter(|&a| along[a] != 0.0)
            .map(|a| {
                let edge = f64::from(cell[a]) + f64::from(u8::from(along[a] > 0.0));
                (a, (edge - eyes[a]) / along[a])
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        if at > reach {
            return None;
        }
        cell[axis] += if along[axis] > 0.0 { 1 } else { -1 };
    }
}

#[allow(clippy::cast_possible_truncation, reason = "a position in the world")]
fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// The side by which the ray enters what is in `cell`, if it hits it.
fn enters(
    w: &World<'_>,
    cell: Pos,
    eyes: [f64; 3],
    along: [f64; 3],
    reach: f64,
    sources: bool,
) -> Option<Side> {
    let state = w.get(cell);
    let from = [0, 1, 2].map(|i| eyes[i] - f64::from(cell[i]));
    let fluid = sources
        .then(|| Fluid::of(w, state))
        .flatten()
        .filter(|f| f.source)
        .map(|_| Aabb {
            min: [0.0; 3],
            max: [1.0, SOURCE_HEIGHT, 1.0],
        });
    shape(w, state)
        .iter()
        .chain(&fluid)
        .filter_map(|b| clip(b, from, along))
        .filter(|(at, _)| *at <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, side)| side)
}

fn shape(w: &World<'_>, state: State) -> Vec<Aabb> {
    if w.flag(state, flag::AIR) || w.is(state, "LiquidBlock") {
        return Vec::new();
    }
    let boxes = w.data.shapes.of(state);
    if boxes.is_empty() {
        return vec![Aabb {
            min: [0.0; 3],
            max: [1.0; 3],
        }];
    }
    boxes.to_vec()
}

/// How far along the ray it enters the box, and by which side.
fn clip(b: &Aabb, from: [f64; 3], along: [f64; 3]) -> Option<(f64, Side)> {
    let (mut enter, mut leave, mut side) = (f64::NEG_INFINITY, f64::INFINITY, Side::Up);
    for axis in 0..3 {
        if along[axis] == 0.0 {
            if from[axis] < b.min[axis] || from[axis] > b.max[axis] {
                return None;
            }
            continue;
        }
        let low = (b.min[axis] - from[axis]) / along[axis];
        let high = (b.max[axis] - from[axis]) / along[axis];
        if low.min(high) > enter {
            enter = low.min(high);
            side = toward(axis, along[axis] < 0.0);
        }
        leave = leave.min(low.max(high));
    }
    (enter <= leave && leave >= 0.0).then_some((enter.max(0.0), side))
}

/// The side of a box that faces up its axis, or down it.
fn toward(axis: usize, up: bool) -> Side {
    let [north, east, south, west] = HORIZONTAL;
    match (axis, up) {
        (0, true) => east,
        (0, false) => west,
        (1, true) => Side::Up,
        (1, false) => Side::Down,
        (_, true) => south,
        (_, false) => north,
    }
}
