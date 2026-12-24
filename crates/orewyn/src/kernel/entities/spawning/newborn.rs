//! The animals that appear with newly generated chunks
//! ([ADR i0682](../../../../../../docs/adr/i0682-animals-of-new-chunks.md)).
//!
//! `ponytail:` mobs are in no chunk data, so these go when their chunk unloads, as all natural
//! mobs do, and do not come back. Upgrade path: save mobs with the entities of their chunk.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::game_rules::SPAWN_MOBS;
use orewyn_shared::world::spawning::Cycle;

use crate::kernel::tick::State;

impl State {
    /// Spawns the animals of each chunk that generation finished since the last tick.
    pub(super) fn populate_new_chunks(&mut self) {
        let worlds: Vec<String> = self
            .chunks
            .iter()
            .filter(|(_, c)| !c.newborn.is_empty())
            .map(|(world, _)| world.clone())
            .collect();
        for world in worlds {
            let Some(chunks) = self.chunks.get_mut(&world) else {
                continue;
            };
            let newborn = std::mem::take(&mut chunks.newborn);
            // Vanilla asks the rule when it generates, so a chunk made without it stays empty.
            if !self.rules_of(&world).bool(SPAWN_MOBS) {
                continue;
            }
            for pos in newborn {
                self.populate(&world, pos);
            }
        }
    }

    fn populate(&mut self, world: &str, pos: ChunkPos) {
        let day_time = self.time_of(world).day;
        let border = self.border_of(world).bounds();
        let Some(view) = self.chunks.get(world) else {
            return;
        };
        let Some(spawning) = &view.providers.spawning else {
            return;
        };
        let cycle = Cycle {
            seed: view.seed(),
            tick: self.tick,
            day_time,
            players: &[],
            mobs: &[],
            rules: &[],
            bodies: &[],
            chunks: &[],
            spawn_point: None,
            border,
            monsters: false,
        };
        let new = spawning.generation(view, &cycle, pos);
        let seed = view.seed().cast_unsigned();
        for mob in new {
            self.add_natural(world, seed, &mob, None);
        }
    }
}
