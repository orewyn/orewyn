//! Where a hanging entity is and what it needs, as vanilla computes it.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::chunks::WorldChunks;

/// The step out of each face, 0 (down) to 5 (east).
const NORMALS: [Pos; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

/// Vanilla's distance from the middle of a block to the middle of what hangs in it.
const DEPTH: f64 = 0.468_75;

pub(super) fn step([x, y, z]: Pos, face: u8, by: i32) -> Pos {
    let [dx, dy, dz] = *NORMALS.get(usize::from(face)).unwrap_or(&[0; 3]);
    [x + dx * by, y + dy * by, z + dz * by]
}

/// The face counterclockwise of a side, which a painting grows towards. Up and down have
/// none, and only item frames of one block face them.
const fn widening(face: u8) -> u8 {
    match face {
        2 => 4,
        3 => 5,
        4 => 3,
        _ => 2,
    }
}

/// The blocks that an entity of this size at `block` takes.
pub(super) fn cells(block: Pos, face: u8, [width, height]: [u8; 2]) -> Vec<Pos> {
    let span = |size: u8| -(i32::from(size) - 1) / 2..=i32::from(size) / 2;
    span(width)
        .flat_map(|along| {
            span(height).map(move |up| {
                let [x, y, z] = step(block, widening(face), along);
                [x, y + up, z]
            })
        })
        .collect()
}

/// The middle of the entity, which is where it is saved.
pub(super) fn middle(block: Pos, face: u8, [width, height]: [u8; 2]) -> [f64; 3] {
    let even = |size: u8| if size.is_multiple_of(2) { 0.5 } else { 0.0 };
    let normal = step([0; 3], face, 1).map(f64::from);
    let side = step([0; 3], widening(face), 1).map(f64::from);
    let mut at = block.map(|v| f64::from(v) + 0.5);
    for ((a, n), s) in at.iter_mut().zip(normal).zip(side) {
        *a += s * even(width) - n * DEPTH;
    }
    at[1] += even(height);
    at
}

/// `[yaw, pitch]` of an entity that faces this way.
pub(super) const fn facing(face: u8) -> [f32; 2] {
    match face {
        0 => [0.0, 90.0],
        1 => [0.0, -90.0],
        2 => [180.0, 0.0],
        4 => [90.0, 0.0],
        5 => [270.0, 0.0],
        _ => [0.0, 0.0],
    }
}

/// Whether nothing blocks the way through a block of a loaded chunk.
pub(super) fn free(chunks: &WorldChunks, at: Pos) -> bool {
    let traits = chunks.state(at).and_then(|s| chunks.traits(s));
    traits.is_some_and(|t| !t.blocks_motion)
}

/// Whether the cells are empty and the blocks behind them hold what hangs there. Leash knots
/// need the same check for their fence.
///
/// `ponytail:` whole cubes by `blocks_motion`, and no repeater or comparator holds. Upgrade
/// path: the collision shapes, when hanging entities pop off (milestone 0.3.1).
pub(super) fn holds(chunks: &WorldChunks, cells: &[Pos], face: u8) -> bool {
    cells.iter().all(|&cell| {
        let behind = step(cell, face, -1);
        let solid = chunks.state(behind).is_some() && !free(chunks, behind);
        free(chunks, cell) && solid
    })
}
