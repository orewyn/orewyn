//! The animals that appear with newly generated chunks
//! ([ADR i0682](../../../../../../docs/adr/i0682-animals-of-new-chunks.md)).
//!
//! `ponytail:` mobs are in no chunk data, so these go when their chunk unloads, as all natural
//! mobs do, and do not come back. Upgrade path: save mobs with the entities of their chunk.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::game_rules::SPAWN_MOBS;
use orewyn_shared::world::spawning::{Category, Cycle, NewMob, SpawnRule};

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
            let animals = chunks.has_animals() && self.rules_of(&world).bool(SPAWN_MOBS);
            for pos in newborn {
                if animals {
                    self.populate(&world, pos);
                }
                // The mobs of a structure come with it, whatever the game rules say.
                self.settle_structure(&world, pos);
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

    /// Spawns the mobs of plugins that the structure templates of a new chunk hold
    /// ([ADR i0209](../../../../../../docs/adr/i0209-plugin-mobs-of-structure-templates.md)).
    /// As in vanilla they are persistent: they neither despawn nor count towards a cap.
    fn settle_structure(&mut self, world: &str, pos: ChunkPos) {
        let Some(view) = self.chunks.get(world) else {
            return;
        };
        let (Some(spawning), Some(chunk)) = (&view.providers.spawning, view.full(pos)) else {
            return;
        };
        let plugins = self.spawn_rules(world);
        let declared: Vec<&SpawnRule> = plugins.iter().map(|(_, rule)| *rule).collect();
        if declared.is_empty() {
            return;
        }
        let new: Vec<(NewMob, (String, Category))> = spawning
            .structure_mobs(&chunk.opaque, &declared)
            .into_iter()
            .filter_map(|mob| {
                let &(id, rule) = plugins.get(mob.rule?)?;
                Some((mob, (id.to_owned(), rule.category)))
            })
            .collect();
        let seed = view.seed().cast_unsigned();
        let first = !new.is_empty()
            && self
                .chunks
                .get_mut(world)
                .is_some_and(|c| c.settled.insert(pos));
        if !first {
            return;
        }
        for (mob, by) in new {
            if let Some(id) = self.add_natural(world, seed, &mob, Some(by))
                && let Some(entity) = self.entities.all.get_mut(&id)
            {
                entity.natural = None;
            }
        }
    }
}
