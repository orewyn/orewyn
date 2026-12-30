//! The animals that appear with newly generated chunks
//! ([ADR-0408](../../../../../docs/adr/ADR-0408-animals-of-new-chunks.md)).

use orewyn_shared::world::game_rules::SPAWN_MOBS;
use orewyn_shared::world::spawning::{Cycle, NewMob};
use orewyn_shared::world::{ChunkPos, SavedEntity};

use crate::kernel::tick::State;

impl State {
    /// Spawns the animals of each chunk that generation finished since the last tick.
    pub(crate) fn populate_new_chunks(&mut self) {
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
        // A chunk with animals is not made again, or they would come twice.
        if !new.is_empty()
            && let Some(chunks) = self.chunks.get_mut(world)
        {
            chunks.touch(pos);
        }
        for mob in new {
            if let Some(id) = self.add_natural(world, seed, &mob, None) {
                self.outfit(id);
            }
        }
    }

    /// What of the stored entities of a chunk that arrived is still to be taken up as it
    /// is. Those of a newly generated chunk are the mobs of its structure templates: one that
    /// a plugin's spawn rule looks like appears as that plugin's mob instead, once while the
    /// instance runs
    /// ([ADR-0277](../../../../../docs/adr/ADR-0277-plugin-mobs-of-structure-templates.md)).
    pub(crate) fn settle_structure(
        &mut self,
        world: &str,
        pos: ChunkPos,
        stored: Vec<SavedEntity>,
    ) -> Vec<SavedEntity> {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return stored;
        };
        if !chunks.newborn.contains(&pos) {
            return stored;
        }
        // A chunk that was unloaded unchanged is generated again with the same mobs. A
        // vanilla one left with it, so it comes again; a plugin's mob stayed.
        let first = chunks.settled.insert(pos);
        let seed = chunks.seed().cast_unsigned();
        let mut vanilla = Vec::new();
        let mut taken = Vec::new();
        let rules = self.spawn_rules();
        for saved in stored {
            let kind = saved.kind.strip_prefix("minecraft:").unwrap_or(&saved.kind);
            // Of two rules for one type, that of the plugin whose ID sorts first counts.
            let rule = rules.iter().find(|(_, rule)| rule.looks == kind);
            let Some(&(id, rule)) = rule else {
                vanilla.push(saved);
                continue;
            };
            let mob = NewMob {
                kind: kind.to_owned(),
                position: saved.position,
                yaw: saved.rotation.yaw,
                // A mob of a structure is persistent, so it has no body of the spawn cycle.
                width: 0.0,
                height: 0.0,
                rule: None,
                looks: None,
            };
            taken.push((mob, (id.to_owned(), rule.category)));
        }
        for (mob, by) in taken.into_iter().filter(|_| first) {
            if let Some(id) = self.add_natural(world, seed, &mob, Some(by))
                && let Some(entity) = self.entities.all.get_mut(&id)
            {
                entity.natural = None;
            }
        }
        vanilla
    }
}
