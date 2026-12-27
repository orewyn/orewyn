//! Where a hanging entity is and what it needs, as vanilla computes it.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::{normal, widening};

use crate::kernel::chunks::WorldChunks;

pub(super) fn step([x, y, z]: Pos, face: u8, by: i32) -> Pos {
    let [dx, dy, dz] = normal(face);
    [x + dx * by, y + dy * by, z + dz * by]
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
