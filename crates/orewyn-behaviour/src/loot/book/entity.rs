//! The roll of the table of a mob that died.

use orewyn_shared::world::loot::{EntityLoot, LootStack, Slayer};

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
        let held = match loot.killer {
            Some(Slayer::Player(held)) => held.map(tool),
            _ => None,
        };
        let equipment: Vec<_> = held.iter().map(|h| ("mainhand", h)).collect();
        let killer = loot.killer.map(|slayer| match slayer {
            Slayer::Mob(mob) => Entity {
                entity_type: mob,
                living: true,
                ..Entity::default()
            },
            Slayer::Player(_) => Entity {
                equipment: &equipment,
                ..player()
            },
        });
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
            size: loot.size,
            on_fire: loot.on_fire,
            ..Entity::default()
        };
        let context = LootContext {
            this_entity: Some(&dying),
            attacker: killer.as_ref(),
            direct_attacker: killer.as_ref(),
            killed_by_player: loot.by_player,
            // `ponytail:` every death reads as a player's swing. Upgrade path: pass the
            // damage type of the death.
            damage_type: Some("minecraft:player_attack"),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        out.iter().map(neutral).collect()
    }
}
