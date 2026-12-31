//! What the instance does for a monster spawner that a plugin runs: its block entity, the
//! mob that a spawn egg gives it and the spawn rules of its mobs.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::tick::State;

mod egg;
mod rules;

pub(crate) use egg::egg_of;
pub(crate) use rules::{Surroundings, body_of, count_in, may_appear};

const BLOCK: &str = "minecraft:spawner";
const ENTITY: &str = "minecraft:mob_spawner";

/// The block entity type of the block named `block`, if it is a spawner.
pub(crate) fn entity_of(block: &str) -> Option<&'static str> {
    (block == BLOCK).then_some(ENTITY)
}

impl State {
    /// Whether there is a spawner at `pos`.
    fn is_spawner(&self, world: &str, pos: Pos) -> bool {
        self.chunks
            .get(world)
            .and_then(|c| c.block_name_at(pos))
            .is_some_and(|name| name == BLOCK)
    }
}
