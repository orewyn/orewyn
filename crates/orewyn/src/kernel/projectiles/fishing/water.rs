//! What the bobber asks of the water around it.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::physics::{BlockReader as _, Physics};

use super::super::step::Blocks;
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

/// What a block is to open water.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Above,
    Inside,
    No,
}

fn kind(chunks: &WorldChunks, physics: &dyn Physics, pos: Pos) -> Open {
    let Some(state) = Blocks(chunks).block(pos[0], pos[1], pos[2]) else {
        return Open::No;
    };
    let name = chunks.registry().and_then(|r| r.block_name(state));
    if matches!(
        name,
        Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:lily_pad")
    ) {
        return Open::Above;
    }
    let source = chunks.is_water(state) && level(chunks, state).is_none_or(|l| l == 0);
    if source && physics.boxes(state).is_empty() {
        Open::Inside
    } else {
        Open::No
    }
}

/// Vanilla's open water: four flat 5 by 5 layers from below the bobber, each all water or all
/// air, with no water above air.
pub(super) fn is_open(chunks: &WorldChunks, physics: &dyn Physics, [x, y, z]: Pos) -> bool {
    let mut below = Open::No;
    for dy in -1..=2 {
        let mut layer = None;
        for dx in -2..=2 {
            for dz in -2..=2 {
                let here = kind(chunks, physics, [x + dx, y + dy, z + dz]);
                layer = Some(layer.map_or(here, |l| if l == here { l } else { Open::No }));
            }
        }
        let layer = layer.unwrap_or(Open::No);
        match layer {
            Open::No => return false,
            Open::Above if below == Open::No => return false,
            Open::Inside if below == Open::Above => return false,
            _ => below = layer,
        }
    }
    true
}
