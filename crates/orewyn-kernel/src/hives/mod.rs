//! Beehives and bee nests: the bees that are in them
//! ([ADR-0494](../../../../docs/adr/ADR-0494-bees-live-in-hives.md)).
//!
//! The bees are only in the block entity, so they are saved with the chunk. They go in and
//! come out when a plugin says
//! ([ADR-0743](../../../../../docs/adr/ADR-0743-a-plugin-moves-the-bees-of-a-hive.md)).
//! A broken hive lets its bees out.
//!
//! `ponytail:` smoke, fire, anger and stinging are not here yet. Upgrade path: issue 810.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::tick::State;
use crate::model::item::Occupant;
use crate::model::{NamedSound, SoundCategory};

mod forage;
mod moves;

/// The bees that a hive holds.
const ROOM: usize = 3;
/// The most bees that a plugin can put into one hive, which bounds its block entity.
const PLUGIN_ROOM: usize = 64;

/// The block entity type of the block named `block`, if it is a hive.
pub(crate) fn entity_of(block: &str) -> Option<&'static str> {
    matches!(block, "minecraft:beehive" | "minecraft:bee_nest").then_some("minecraft:beehive")
}

/// The block before the entrance of a hive that faces `facing`.
fn door([x, y, z]: Pos, facing: &str) -> Pos {
    match facing {
        "south" => [x, y, z + 1],
        "west" => [x - 1, y, z],
        "east" => [x + 1, y, z],
        _ => [x, y, z - 1],
    }
}

impl State {
    /// Which way the hive at `pos` faces; `None` where there is no hive.
    pub(super) fn hive_facing(&self, world: &str, pos: Pos) -> Option<String> {
        let chunks = self.chunks.get(world)?;
        let registry = chunks.registry()?;
        let state = chunks.state(pos)?;
        entity_of(registry.block_name(state)?)?;
        let facing = registry.state(state)?.pairs().find(|p| p.0 == "facing")?.1;
        Some(facing.to_owned())
    }

    pub(super) fn occupants(&self, world: &str, pos: Pos) -> Vec<Occupant> {
        let format = self.inventories.data.format.as_ref();
        let nbt = self.chunks.get(world).and_then(|c| c.block_entity(pos));
        format
            .zip(nbt)
            .map_or_else(Vec::new, |(f, nbt)| f.occupants(nbt))
    }

    pub(super) fn set_occupants(&mut self, world: &str, pos: Pos, occupants: &[Occupant]) {
        let Some(format) = self.inventories.data.format.as_ref() else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let old = chunks.block_entity(pos).unwrap_or_default();
        let new = format.with_occupants(old, occupants);
        chunks.set_block_entity(pos, new);
    }

    pub(super) fn hive_sound(&mut self, world: &str, pos: Pos, name: &str) {
        let sound = NamedSound {
            name: format!("minecraft:block.beehive.{name}"),
            category: SoundCategory::Block,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        };
        self.play_named(world, pos.map(|v| f64::from(v) + 0.5), &sound);
    }
}
