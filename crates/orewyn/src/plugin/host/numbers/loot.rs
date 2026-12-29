//! `host:loot/tables` rolls with a context: a catch (`roll-fishing`) and any other roll
//! (`roll-with`), and predicates and item modifiers in one.

use std::sync::Arc;

use super::{Id, Import, handle};
use orewyn_shared::world::loot::{FishingLoot, LootStack};

mod context;
mod fill;
mod named;
mod reads;

use crate::kernel::{FillTarget, Worlds};
use crate::model::item::ItemData;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;
use crate::plugin::host::written::written;
use context::{Asked, Context, in_world};

/// `host:loot/tables.roll-fishing` and `roll-with`.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "roll-fishing" => import.answer(
            |call,
             (world, table, tool, luck, open_water, x, y, z): (
                Id,
                String,
                Vec<u8>,
                i32,
                bool,
                f64,
                f64,
                f64,
            )| {
                let (worlds, by) = call.by();
                let table = written("the loot table", &table).map_err(failed)?;
                let catch = Catch {
                    plugin: by.plugin,
                    table: &table,
                    tool: &tool,
                    luck,
                    open_water,
                    at: [x, y, z],
                };
                roll(worlds, handle(world), &catch)
            },
        ),
        "roll-with" => import.answer(
            |call, (world, table, context, seed): (Id, String, Context, i64)| {
                let (worlds, by) = call.by();
                let table = written("the loot table", &table).map_err(failed)?;
                let asked = Asked {
                    plugin: by.plugin,
                    table: &table,
                    context: &context,
                    seed,
                };
                roll_with(worlds, handle(world), &asked)
            },
        ),
        "fill" => import.answer(
            |call,
             (world, x, y, z, loot, opener): (
                Id,
                i32,
                i32,
                i32,
                Option<fill::Loot>,
                Option<Id>,
            )| {
                let (worlds, by) = call.by();
                let into = FillTarget::Block([x, y, z]);
                fill::fill(worlds, &by, handle(world), into, loot, opener.map(handle))
            },
        ),
        "fill-entity" => import.answer(
            |call, (world, uuid, loot, opener): (Id, String, Option<fill::Loot>, Option<Id>)| {
                let (worlds, by) = call.by();
                let into = fill::entity(&uuid)?;
                fill::fill(worlds, &by, handle(world), into, loot, opener.map(handle))
            },
        ),
        _ => return named::link(import),
    })
}

/// What one roll is asked for.
struct Catch<'a> {
    plugin: &'a str,
    table: &'a str,
    tool: &'a [u8],
    luck: i32,
    open_water: bool,
    at: [f64; 3],
}

fn roll(worlds: &Worlds, world: Handle, catch: &Catch<'_>) -> Result<Vec<u8>, ContractError> {
    let book = worlds
        .loot_book()
        .ok_or_else(|| failed("this instance has no loot tables"))?;
    let (id, row) = worlds
        .row_of(world)
        .ok_or_else(|| failed("not a live world handle"))?;
    let data = worlds.item_data().map_err(failed)?;
    if !catch.at.iter().all(|v| v.is_finite()) {
        return Err(failed("a position is three finite numbers"));
    }
    #[expect(clippy::cast_possible_truncation, reason = "a block of a world")]
    let block = catch.at.map(|v| v.floor() as i32);
    let biome = worlds.biomes_at(&id, &[block]);
    let rod = tool(&data, catch.tool)?.unwrap_or_else(empty_hand);
    #[expect(clippy::cast_precision_loss, reason = "a few levels")]
    let loot = FishingLoot {
        table: catch.table,
        world: &id,
        world_seed: row.seed,
        plugin: Some(catch.plugin),
        tool: &rod,
        luck: catch.luck as f32,
        open_water: catch.open_water,
        biome: biome
            .first()
            .copied()
            .flatten()
            .and_then(|b| worlds.biome_name(b)),
    };
    let rolled = book.fishing(loot).map_err(failed)?;
    Ok(packed(&data, &rolled))
}

/// The tool of a roll: the one packed item, if there is one.
fn tool(data: &ItemData, packed: &[u8]) -> Result<Option<LootStack>, ContractError> {
    let stack = host_items::read(data, packed, None)?
        .into_iter()
        .find_map(|(_, stack)| stack);
    let format = data.format.as_ref();
    Ok(stack.map(|stack| LootStack {
        count: 1,
        components: format.map_or_else(|| "{}".to_owned(), |f| f.components_json(&stack)),
        item: stack.kind.name.clone(),
    }))
}

/// A rod that is no item.
fn empty_hand() -> LootStack {
    LootStack {
        count: 1,
        components: "{}".to_owned(),
        item: "minecraft:air".to_owned(),
    }
}

fn roll_with(worlds: &Worlds, world: Handle, asked: &Asked<'_>) -> Result<Vec<u8>, ContractError> {
    in_world(worlds, world, asked, None, |book, data, loot| {
        let rolled = book.roll_with(loot).map_err(failed)?;
        Ok(packed(data, &rolled))
    })
}

/// The stacks of a roll as `host:inventory` packs them.
fn packed(data: &Arc<ItemData>, rolled: &[LootStack]) -> Vec<u8> {
    let Some(format) = &data.format else {
        return Vec::new();
    };
    let stacks: Vec<_> = rolled
        .iter()
        .filter_map(|s| format.loot_stack(&data.table, &s.item, s.count, &s.components))
        .collect();
    let mut out = Vec::new();
    let slots = (0..=u8::MAX).zip(&stacks);
    host_items::pack(&mut out, slots);
    out
}
