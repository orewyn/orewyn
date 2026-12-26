//! A fire in an obsidian frame fills the frame with portal blocks (vanilla's
//! `BaseFireBlock.onPlace`).

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::portal::{Cell, find_empty};

use crate::kernel::chunks::{NETHER_PORTAL, WorldChunks};

fn is_fire(name: &str) -> bool {
    matches!(name, "minecraft:fire" | "minecraft:soul_fire")
}

fn cell(chunks: &WorldChunks, pos: Pos) -> Cell {
    let Some(name) = chunks.block_name_at(pos) else {
        return Cell::Other;
    };
    match name {
        NETHER_PORTAL => Cell::Portal,
        "minecraft:obsidian" => Cell::Frame,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => Cell::Open,
        name if is_fire(name) => Cell::Open,
        _ => Cell::Other,
    }
}

/// The portal blocks that the state just set at `pos` lights: those of the frame around it,
/// when it is a fire. Portals light in the overworld and the Nether, not in the End.
pub(crate) fn lit(chunks: &WorldChunks, pos: Pos) -> Vec<(Pos, u32)> {
    if !chunks.lights_portals()
        || chunks.dimension() == Dimension::END
        || !chunks.block_name_at(pos).is_some_and(is_fire)
    {
        return Vec::new();
    }
    let min_y = chunks.dimension().min_y;
    let Some(shape) = find_empty(|p| cell(chunks, p), pos, min_y) else {
        return Vec::new();
    };
    let axis = if shape.axis_x { "x" } else { "z" };
    let state = chunks
        .registry()
        .and_then(|r| r.state_id(NETHER_PORTAL, &[("axis", axis)]));
    let filled = state.map(|s| shape.blocks().map(|p| (p, s)).collect());
    filled.unwrap_or_default()
}
