//! Where a hanging entity is and what it needs, as vanilla computes it.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::{normal, widening};

use crate::kernel::chunks::WorldChunks;

pub(super) fn step([x, y, z]: Pos, face: u8, by: i32) -> Pos {
    let [dx, dy, dz] = <[i32; 3]>::from(normal(face));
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

/// Whether the block behind a cell of this face holds what hangs there, as vanilla: what is
/// solid does, and on a wall a repeater or a comparator too. `None` is for no loaded chunk.
pub(super) fn supports(chunks: &WorldChunks, cell: Pos, face: u8) -> Option<bool> {
    let behind = step(cell, face, -1);
    chunks.state(behind)?;
    // Vanilla's solid blocks, two of which do not block motion.
    let name = chunks.block_name_at(behind);
    let soft = matches!(name, Some("minecraft:cobweb" | "minecraft:bamboo_sapling"));
    let diode = matches!(name, Some("minecraft:repeater" | "minecraft:comparator"));
    Some(!free(chunks, behind) || soft || face >= 2 && diode)
}

/// Whether the cells are empty and the blocks behind them hold what hangs there. Leash knots
/// need the same check for their fence.
pub(super) fn holds(chunks: &WorldChunks, cells: &[Pos], face: u8) -> bool {
    cells
        .iter()
        .all(|&cell| free(chunks, cell) && supports(chunks, cell, face) == Some(true))
}
