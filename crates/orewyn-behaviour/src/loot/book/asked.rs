//! The context that a plugin gives with its facts, and the roll that it asks for in it.

use std::sync::Arc;

use orewyn_shared::world::loot::{
    AskedBlock, AskedLoot, AskedMob, AskedReads, Explore, LootStack, NumberBook, Refused,
};
use serde_json::json;

use super::rolls::{WRITTEN_SEQUENCE, asked, found, neutral, player, tool, written};
use super::{Book, State};
use crate::vanilla::loot::context::{BlockState, Entity, LootContext, LootWorld};
use crate::vanilla::loot::item::{Components, Id, id};
use crate::vanilla::loot::random::LootRandom;
use crate::vanilla::loot::tables::LootTables;
use crate::vanilla::worldgen::random::LegacyRandom;

impl NumberBook for Book {
    fn int(&self, loot: AskedLoot<'_>, reads: AskedReads<'_>) -> Result<i32, Refused> {
        self.with(|state| state.number(&loot, reads))
    }

    fn float(&self, loot: AskedLoot<'_>, reads: AskedReads<'_>) -> Result<f32, Refused> {
        let value: f32 = self.with(|state| state.number(&loot, reads))?;
        let invalid = || format!("Invalid value: {value}");
        value.is_finite().then_some(value).ok_or_else(invalid)
    }
}

/// What the host read of the world around the origin.
pub(super) struct Surroundings<'a> {
    pub(super) biome: Option<&'a str>,
    pub(super) blocks: &'a [AskedBlock<'a>],
    pub(super) explorer: Option<&'a dyn Explore>,
}

impl LootWorld for Surroundings<'_> {
    fn biome(&self, _: [i32; 3]) -> Option<&str> {
        self.biome
    }

    fn block(&self, offset: [i32; 3]) -> Option<BlockState<'_>> {
        let found = self.blocks.iter().find(|b| b.offset == offset.into())?;
        Some(BlockState {
            block: found.block,
            properties: &found.properties,
        })
    }

    // ponytail: `skip_existing_chunks` is not read and no biome preview is drawn. Upgrade
    // path: skip the starts of generated chunks, and draw the preview when the map is made.
    fn exploration_map(
        &self,
        destination: &str,
        decoration: &str,
        zoom: i32,
        _skip_existing: bool,
    ) -> Option<Components> {
        let found = self.explorer?.map(destination, zoom)?;
        let (x, z) = (f64::from(found.at.x), f64::from(found.at.z));
        let marker =
            json!({ "type": id(decoration).to_string(), "x": x, "z": z, "rotation": 180.0 });
        Some(Components::from([
            (id("map_id"), Arc::new(json!(found.map))),
            (id("map_decorations"), Arc::new(json!({ "+": marker }))),
        ]))
    }
}

impl State {
    /// [`LootBook::roll_with`](orewyn_shared::world::loot::LootBook::roll_with).
    pub(super) fn roll_with(&mut self, loot: AskedLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        let written = written(&self.tables, loot.table)?;
        let name = match &written {
            Some(_) => id(WRITTEN_SEQUENCE),
            None => id(loot.table),
        };
        let table = match &written {
            Some(table) => table,
            None => found(&self.tables, &name)?,
        };
        let sequence = table
            .random_sequence()
            .map_or_else(|| Id::clone(&name), Id::clone);
        let mut out = Vec::new();
        self.in_context(&loot, &sequence, |tables, context, random| {
            if let Some(table) = written.as_ref().or_else(|| tables.get(&name)) {
                tables.roller().roll(table, context, random, &mut out);
            }
        });
        Ok(out.iter().map(neutral).collect())
    }

    /// Calls `f` with the context of `loot` and its random source: that of its seed, else the
    /// plugin's sequence `sequence`.
    pub(super) fn in_context<T>(
        &mut self,
        loot: &AskedLoot<'_>,
        sequence: &Id,
        f: impl FnOnce(&LootTables, &LootContext<'_>, &mut dyn LootRandom) -> T,
    ) -> T {
        let mut seeded;
        let random: &mut dyn LootRandom = if loot.seed == 0 {
            let sequences = asked(&mut self.asked, loot.plugin, loot.world, loot.world_seed);
            sequences.get(sequence)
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
        let around = Surroundings {
            biome: loot.biome,
            blocks: loot.around,
            explorer: None,
        };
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
            world: Some(&around),
            ..LootContext::default()
        };
        f(&self.tables, &context, random)
    }
}
