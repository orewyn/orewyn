//! What the bobber asks of the water around it.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use crate::kernel::chunks::WorldChunks;

/// The share of its block that the water at `pos` fills; 0 for none.
pub(super) fn height(chunks: &WorldChunks, [x, y, z]: Pos) -> f64 {
    let Some(amount) = amount(chunks, [x, y, z]) else {
        return 0.0;
    };
    if self::amount(chunks, [x, y + 1, z]).is_some() {
        1.0
    } else {
        f64::from(amount) / 9.0
    }
}

/// The amount of the water at `pos`, 8 for a source.
fn amount(chunks: &WorldChunks, pos: Pos) -> Option<u8> {
    let state = chunks.state(pos)?;
    if !chunks.is_water(state) {
        return None;
    }
    let level = level(chunks, state).unwrap_or(0);
    // Falling water and water in another block are full.
    Some(if level >= 8 { 8 } else { 8 - level })
}

/// The `level` of a block of water itself.
fn level(chunks: &WorldChunks, state: u32) -> Option<u8> {
    let registry = chunks.registry()?;
    if registry.block_name(state)? != "minecraft:water" {
        return None;
    }
    let found = registry.state(state)?;
    let mut pairs = found.pairs();
    pairs.find(|(k, _)| *k == "level")?.1.parse().ok()
}
