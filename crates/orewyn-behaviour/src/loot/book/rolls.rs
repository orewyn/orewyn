//! Rolling the tables of a book: the plugin's test roll and the fill of a container.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use orewyn_shared::world::loot::{BlockLoot, ContainerLoot, FishingLoot, LootStack, Refused};
use serde_json::{Map, Value};

use super::State;
use super::asked::Surroundings;
use crate::vanilla::loot::compute;
use crate::vanilla::loot::context::{BlockState, Entity, LootContext, LootWorld};
use crate::vanilla::loot::entry::LootTable;
use crate::vanilla::loot::fill::fill;
use crate::vanilla::loot::item::{Components, Id, ItemStack, id};
use crate::vanilla::loot::random::{LootRandom, RandomSequences};
use crate::vanilla::loot::tables::LootTables;
use crate::vanilla::worldgen::random::LegacyRandom;

/// The sequence of a written table without one of its own.
pub(super) const WRITTEN_SEQUENCE: &str = "minecraft:loot";

/// The player of a roll, as far as conditions ask.
pub(super) fn player<'a>() -> Entity<'a> {
    Entity {
        entity_type: "minecraft:player",
        living: true,
        ..Entity::default()
    }
}

/// The world of a roll that a plugin or a bobber makes, of which the tables ask the biome.
pub(super) struct Biome<'a>(pub(super) Option<&'a str>);

impl LootWorld for Biome<'_> {
    fn biome(&self, _: [i32; 3]) -> Option<&str> {
        self.0
    }

    fn block(&self, _: [i32; 3]) -> Option<BlockState<'_>> {
        None
    }
}

/// A tool from its neutral form.
pub(super) fn tool(stack: &LootStack) -> ItemStack {
    let mut out = ItemStack::new(id(&stack.item), stack.count);
    out.components.extend(components(&stack.components));
    out
}

/// The components of a JSON object; none for any other text.
fn components(json: &str) -> Components {
    let object = serde_json::from_str(json).ok();
    let object: Map<String, Value> = object.unwrap_or_default();
    let entries = object.into_iter();
    entries.map(|(k, v)| (id(&k), Arc::new(v))).collect()
}

pub(super) fn neutral(stack: &ItemStack) -> LootStack {
    let components = stack.components.iter();
    let components = components.map(|(k, v)| (k.to_string(), Value::clone(v)));
    LootStack {
        item: stack.item.to_string(),
        count: stack.count,
        components: Value::Object(components.collect::<Map<_, _>>()).to_string(),
    }
}

/// The random sequences of a plugin in a world.
pub(super) fn asked<'a>(
    all: &'a mut BTreeMap<(String, String), RandomSequences>,
    plugin: &str,
    world: &str,
    world_seed: i64,
) -> &'a mut RandomSequences {
    all.entry((plugin.to_owned(), world.to_owned()))
        .or_insert_with(|| RandomSequences::new(world_seed))
}

/// The random sequences of a world, which the tick draws from.
pub(super) fn of_world<'a>(
    all: &'a mut BTreeMap<String, RandomSequences>,
    world: &str,
    world_seed: i64,
) -> &'a mut RandomSequences {
    all.entry(world.to_owned())
        .or_insert_with(|| RandomSequences::new(world_seed))
}

/// The table of `text` if it is written out as JSON, `None` if `text` names one.
pub(super) fn written(tables: &LootTables, text: &str) -> Result<Option<LootTable>, Refused> {
    let parsed = compute::written(text).map(|json| tables.written(&json));
    parsed.transpose().map_err(|e| e.to_string())
}

/// The table `name`; the refusal names it when there is none.
pub(super) fn found<'a>(tables: &'a LootTables, name: &Id) -> Result<&'a LootTable, Refused> {
    let table = tables.get(name);
    table.ok_or_else(|| format!("there is no loot table `{name}`"))
}

impl State {
    /// [`LootBook::roll`](orewyn_shared::world::loot::LootBook::roll).
    pub(super) fn lines(&self, table: &str, seed: i64) -> Result<String, Refused> {
        let written = written(&self.tables, table)?;
        let table = match &written {
            Some(table) => table,
            None => found(&self.tables, &id(table))?,
        };
        let mut out = Vec::new();
        let mut random = LegacyRandom::new(seed);
        let context = LootContext::default();
        self.tables
            .roller()
            .roll(table, &context, &mut random, &mut out);
        let mut lines = String::new();
        for stack in out.iter().map(neutral) {
            let LootStack {
                item,
                count,
                components,
            } = stack;
            // Writing to a `String` cannot fail.
            let _ = writeln!(lines, "{item}\t{count}\t{components}");
        }
        Ok(lines)
    }

    /// [`LootBook::reward`](orewyn_shared::world::loot::LootBook::reward).
    pub(super) fn reward(
        &mut self,
        world: &str,
        world_seed: i64,
        table: &str,
    ) -> Result<Vec<LootStack>, Refused> {
        let name = id(table);
        let table = found(&self.tables, &name)?;
        let sequences = of_world(&mut self.sequences, world, world_seed);
        let random = sequences.get(table.random_sequence().unwrap_or(&name));
        let winner = player();
        let context = LootContext {
            this_entity: Some(&winner),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        Ok(out.iter().map(neutral).collect())
    }

    /// The roll of a fishing catch.
    pub(super) fn fishing(&mut self, loot: FishingLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        let written = written(&self.tables, loot.table)?;
        let (table, name) = if let Some(table) = &written {
            (table, id(WRITTEN_SEQUENCE))
        } else {
            let name = id(loot.table);
            (found(&self.tables, &name)?, name)
        };
        let sequences = match loot.plugin {
            Some(plugin) => asked(&mut self.asked, plugin, loot.world, loot.world_seed),
            None => of_world(&mut self.sequences, loot.world, loot.world_seed),
        };
        let random = sequences.get(table.random_sequence().unwrap_or(&name));
        let rod = tool(loot.tool);
        let bobber = Entity {
            entity_type: "minecraft:fishing_bobber",
            in_open_water: Some(loot.open_water),
            ..Entity::default()
        };
        let water = Biome(loot.biome);
        let context = LootContext {
            luck: loot.luck,
            tool: Some(&rod),
            this_entity: Some(&bobber),
            world: Some(&water),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        Ok(out.iter().map(neutral).collect())
    }

    /// The drops of a broken block.
    pub(super) fn block_drops(&mut self, loot: BlockLoot<'_>) -> Vec<LootStack> {
        let (space, path) = loot.block.split_once(':').unwrap_or_default();
        let name = id(&format!("{space}:blocks/{path}"));
        let Some(table) = self.tables.get(&name) else {
            return Vec::new();
        };
        let sequences = of_world(&mut self.sequences, loot.world, loot.world_seed);
        let random = sequences.get(table.random_sequence().unwrap_or(&name));
        let held = loot.tool.map(tool);
        let breaker = loot.by_player.then(player);
        let block_entity = loot.block_entity.map(components);
        let context = LootContext {
            tool: held.as_ref(),
            this_entity: breaker.as_ref(),
            explosion_radius: loot.explosion_radius,
            block_state: Some(BlockState {
                block: loot.block,
                properties: loot.properties,
            }),
            block_entity: block_entity.as_ref(),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        out.iter().map(neutral).collect()
    }

    /// The roll of a container's table.
    pub(super) fn fill(
        &mut self,
        loot: ContainerLoot<'_>,
        free: Vec<usize>,
    ) -> Result<Vec<(usize, LootStack)>, Refused> {
        let name = id(loot.table);
        let table = found(&self.tables, &name)?;
        let mut seeded;
        let random: &mut dyn LootRandom = if loot.seed == 0 {
            let sequences = of_world(&mut self.sequences, loot.world, loot.world_seed);
            sequences.get(table.random_sequence().unwrap_or(&name))
        } else {
            seeded = LegacyRandom::new(loot.seed);
            &mut seeded
        };
        // ponytail: the world finds no structures, so a treasure map stays blank.
        // Upgrade path: give the roll the structure search of `locate`.
        let opener = player();
        let around = Surroundings {
            biome: loot.biome,
            blocks: &[],
        };
        let context = LootContext {
            luck: loot.luck,
            world: Some(&around),
            this_entity: Some(&opener),
            ..LootContext::default()
        };
        let mut out = Vec::new();
        self.tables.roller().roll(table, &context, random, &mut out);
        let placed = fill(out, free, random);
        Ok(placed.iter().map(|(at, s)| (*at, neutral(s))).collect())
    }
}
