//! Beehives and bee nests: the bees that are in them, as in vanilla
//! ([ADR-0494](../../../../../docs/adr/ADR-0494-bees-live-in-hives.md)).
//!
//! A world keeps the places of its hives (`LiveState::hives`), taken up when a block is set
//! or a chunk is loaded. The bees themselves are only in the block entity, so they are saved
//! with the chunk.
//!
//! With `vanilla:hives` off, bees go in and come out only when a plugin says
//! ([ADR-0737](../../../../../docs/adr/ADR-0737-a-plugin-moves-the-bees-of-a-hive.md)).
//! A broken hive still lets its bees out.
//!
//! `ponytail:` the time inside is counted once a second, so a bee comes out up to a second
//! late, and smoke, fire, anger and stinging are not here yet. Upgrade path: issue 810.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::tick::State;
use crate::model::item::Occupant;
use crate::model::{NamedSound, SoundCategory};
use crate::plugin::Part;

mod forage;
mod moves;

/// How often the hives look after their bees.
const EVERY: u64 = 20;
/// The bees that a hive holds.
const ROOM: usize = 3;
/// The most bees that a plugin can put into one hive, which bounds its block entity.
const PLUGIN_ROOM: usize = 64;
/// The ticks inside of a bee with nectar, and of one without.
const WITH_NECTAR: u32 = 2_400;
const WITHOUT: u32 = 600;
/// The honey of a full hive.
const FULL: u8 = 5;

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
    /// Takes up the hive at `pos` of a loaded chunk.
    pub(crate) fn wake_hive(&mut self, world: &str, pos: Pos) {
        if self.hive_facing(world, pos).is_some()
            && let Some(chunks) = self.chunks.get_mut(world)
        {
            chunks.live.hives.insert(pos);
        }
    }

    /// Which way the hive at `pos` faces; `None` where there is no hive.
    pub(super) fn hive_facing(&self, world: &str, pos: Pos) -> Option<String> {
        let chunks = self.chunks.get(world)?;
        let registry = chunks.registry()?;
        let state = chunks.state(pos)?;
        entity_of(registry.block_name(state)?)?;
        let facing = registry.state(state)?.pairs().find(|p| p.0 == "facing")?.1;
        Some(facing.to_owned())
    }

    pub(super) fn honey(&self, world: &str, pos: Pos) -> u8 {
        let level = self.chunks.get(world).and_then(|c| {
            let info = c.registry()?.state(c.state(pos)?)?;
            info.pairs().find(|p| p.0 == "honey_level")?.1.parse().ok()
        });
        level.unwrap_or(0)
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

    /// Once a second: counts the time of the bees inside, and lets those out whose time
    /// has come, unless it is night or it rains.
    pub(crate) fn tick_hives(&mut self) {
        if !self.tick.is_multiple_of(EVERY) || !self.cfg.parts.on(Part::Hives) {
            return;
        }
        let all: Vec<(String, Pos)> = self
            .chunks
            .iter()
            .flat_map(|(world, c)| c.live.hives.iter().map(move |&p| (world.clone(), p)))
            .collect();
        for (world, pos) in all {
            let [x, _, z] = pos;
            let loaded = self
                .chunks
                .get(&world)
                .is_some_and(|c| c.full(ChunkPos::of_block(x, z)).is_some());
            if !loaded || self.hive_facing(&world, pos).is_none() {
                // A chunk that left takes it up again when it loads.
                if let Some(chunks) = self.chunks.get_mut(&world) {
                    chunks.live.hives.remove(&pos);
                }
            } else if self.activity.in_footprint(&world, x, z) {
                self.tick_hive(&world, pos);
            }
        }
    }

    fn tick_hive(&mut self, world: &str, pos: Pos) {
        let inside = self.occupants(world, pos);
        if inside.is_empty() {
            return;
        }
        let stays = self.stays_in_hive(world);
        let mut kept = Vec::with_capacity(inside.len());
        for mut bee in inside {
            bee.ticks = bee.ticks.saturating_add(u32::try_from(EVERY).unwrap_or(1));
            if stays || bee.ticks <= bee.min_ticks || !self.free_bee(world, pos, &bee, true) {
                kept.push(bee);
            }
        }
        self.set_occupants(world, pos, &kept);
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
