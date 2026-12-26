//! The roll of the table of a mob that a player or a mob killed, `LivingEntity.dropFromLootTable`.

use orewyn_shared::world::loot::{EntityLoot, LootStack};

use super::State;
use super::rolls::{neutral, player, tool};
use crate::vanilla::loot::context::{Entity, LootContext};
use crate::vanilla::loot::item::id;
use crate::vanilla::loot::random::RandomSequences;

impl State {
    /// [`LootBook::entity_drops`](orewyn_shared::world::loot::LootBook::entity_drops).
    pub(super) fn entity_drops(&mut self, loot: EntityLoot<'_>) -> Vec<LootStack> {
        let (space, path) = loot.entity.split_once(':').unwrap_or_default();
        let own = || id(&format!("{space}:entities/{path}"));
        let name = loot.table.map_or_else(own, id);
        let Some(table) = self.tables.get(&name) else {
            return Vec::new();
        };
        let sequences = self
            .sequences
            .entry(loot.world.to_owned())
            .or_insert_with(|| RandomSequences::new(loot.world_seed));
        let random = sequences.get(table.random_sequence().unwrap_or(&name));
        let held = loot.tool.map(tool);
        let equipment: Vec<_> = held.iter().map(|h| ("mainhand", h)).collect();
        let killer = match loot.killer {
            Some(mob) => Entity {
                entity_type: mob,
                living: true,
                ..Entity::default()
            },
            None => Entity {
                equipment: &equipment,
                ..player()
            },
        };
        let components: Vec<_> = loot
            .color
            .map(|c| ("minecraft:sheep/color", c))
            .into_iter()
            .collect();
        let dying = Entity {
            entity_type: loot.entity,
            living: true,
            components: &components,
            sheared: Some(loot.sheared),
            on_fire: loot.on_fire,
            ..Entity::default()
        };
        let context = LootContext {
            this_entity: Some(&dying),
            attacker: Some(&killer),
            direct_attacker: Some(&killer),
            killed_by_player: loot.killer.is_none(),
            damage_type: Some("minecraft:player_attack"),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        out.iter().map(neutral).collect()
    }
}
