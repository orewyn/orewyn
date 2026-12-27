//! The roll that a plugin asks for, with the facts that it gives.

use orewyn_shared::world::loot::{AskedLoot, AskedMob, LootStack, Refused};

use super::State;
use super::rolls::{Biome, asked, neutral, player, tool};
use crate::vanilla::loot::context::{BlockState, Entity, LootContext};
use crate::vanilla::loot::item::id;
use crate::vanilla::loot::random::LootRandom;
use crate::vanilla::worldgen::random::LegacyRandom;

impl State {
    /// [`LootBook::roll_with`](orewyn_shared::world::loot::LootBook::roll_with).
    pub(super) fn roll_with(&mut self, loot: AskedLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        let name = id(loot.table);
        let table = self
            .tables
            .get(&name)
            .ok_or_else(|| format!("there is no loot table `{name}`"))?;
        let mut seeded;
        let random: &mut dyn LootRandom = if loot.seed == 0 {
            let sequences = asked(&mut self.asked, loot.plugin, loot.world, loot.world_seed);
            sequences.get(table.random_sequence().unwrap_or(&name))
        } else {
            seeded = LegacyRandom::new(loot.seed);
            &mut seeded
        };
        let held = loot.tool.map(tool);
        let equipment: Vec<_> = held.iter().map(|h| ("mainhand", h)).collect();
        let killer = loot.killer.map(|kind| {
            if kind == "minecraft:player" {
                Entity {
                    equipment: &equipment,
                    ..player()
                }
            } else {
                Entity {
                    entity_type: kind,
                    living: true,
                    ..Entity::default()
                }
            }
        });
        let thrown = loot.direct.map(|entity_type| Entity {
            entity_type,
            ..Entity::default()
        });
        let components: Vec<_> = loot
            .mob
            .and_then(|m| m.color)
            .map(|c| ("minecraft:sheep/color", c))
            .into_iter()
            .collect();
        let mob = loot.mob.map(|m: AskedMob<'_>| Entity {
            entity_type: m.entity,
            living: true,
            components: &components,
            sheared: Some(m.sheared),
            size: m.size,
            on_fire: m.on_fire,
            ..Entity::default()
        });
        let opener = loot.by_player.then(player);
        let biome = Biome(loot.biome);
        let context = LootContext {
            luck: loot.luck,
            explosion_radius: loot.explosion_radius,
            tool: held.as_ref(),
            this_entity: mob.as_ref().or(opener.as_ref()),
            attacker: killer.as_ref(),
            direct_attacker: thrown.as_ref().or(killer.as_ref()),
            killed_by_player: loot.by_player,
            damage_type: loot.damage,
            block_state: loot
                .block
                .map(|(block, properties)| BlockState { block, properties }),
            world: Some(&biome),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        Ok(out.iter().map(neutral).collect())
    }
}
