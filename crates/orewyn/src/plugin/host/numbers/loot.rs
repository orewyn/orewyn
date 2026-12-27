//! `host:loot/tables.roll-fishing`: the roll of a catch for a plugin.

use std::sync::Arc;

use orewyn_shared::world::loot::{FishingLoot, LootStack};

use super::{Id, Import, handle};
use crate::kernel::Worlds;
use crate::model::item::ItemData;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;

/// `host:loot/tables.roll-fishing`.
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
        _ => return None,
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
    #[expect(clippy::cast_precision_loss, reason = "a few levels")]
    let loot = FishingLoot {
        table: catch.table,
        world: &id,
        world_seed: row.seed,
        plugin: Some(catch.plugin),
        tool: &rod(&data, catch.tool)?,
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

/// The tool of the roll: the one packed item, or nothing.
fn rod(data: &ItemData, packed: &[u8]) -> Result<LootStack, ContractError> {
    let stack = host_items::read(data, packed, None)?
        .into_iter()
        .find_map(|(_, stack)| stack);
    let format = data.format.as_ref();
    let components = stack.as_ref().zip(format);
    Ok(LootStack {
        count: 1,
        components: components.map_or_else(|| "{}".to_owned(), |(s, f)| f.components_json(s)),
        item: stack.map_or_else(|| "minecraft:air".to_owned(), |s| s.kind.name.clone()),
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
