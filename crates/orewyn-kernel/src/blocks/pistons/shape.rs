//! The shape of a moving block where it is now.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::{Aabb, Physics};

use super::Push;
use super::geometry::{along, at};
use crate::kernel::chunks::WorldChunks;

/// The state whose shape pushes: a returning piston base pushes as its head.
pub(super) fn pushing_state(chunks: &WorldChunks, push: &Push) -> Option<u32> {
    let registry = chunks.registry()?;
    let moving = push.moving;
    let name = registry.block_name(moving.state)?;
    if moving.extending || !moving.source || !name.ends_with("piston") {
        return Some(moving.state);
    }
    let facing = registry.state(moving.state)?;
    let facing = facing.pairs().find(|p| p.0 == "facing")?.1;
    let kind = if name.ends_with("sticky_piston") {
        "sticky"
    } else {
        "normal"
    };
    let short = if moving.progress > 0.25 {
        "true"
    } else {
        "false"
    };
    registry.state_id(
        "minecraft:piston_head",
        &[("facing", facing), ("short", short), ("type", kind)],
    )
}

/// Where the block of a push is now.
pub(super) fn origin(push: &Push) -> [f64; 3] {
    let moving = push.moving;
    let progress = f64::from(moving.progress);
    let from = if moving.extending {
        progress - 1.0
    } else {
        1.0 - progress
    };
    let offset = along(moving.facing, from);
    std::array::from_fn(|a| f64::from(at_block(push.pos, a)) + at(offset, a))
}

/// The boxes of the block where it is now.
pub(super) fn boxes(physics: &dyn Physics, state: u32, push: &Push) -> Vec<Aabb> {
    let origin = origin(push);
    physics
        .boxes(state)
        .iter()
        .map(|b| b.moved(origin.into()))
        .collect()
}

fn at_block(pos: Pos, axis: usize) -> i32 {
    pos.get(axis).copied().unwrap_or_default()
}
