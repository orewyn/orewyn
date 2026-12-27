//! `host:loot/tables` rolls with a context: a catch (`roll-fishing`) and any other roll
//! (`roll-with`).

use std::sync::Arc;

use orewyn_shared::world::loot::{AskedLoot, AskedMob, FishingLoot, LootStack};
use wasmtime::component::{ComponentType, Lift};

use super::{Id, Import, handle};
use crate::kernel::Worlds;
use crate::model::item::ItemData;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;

/// The WIT record `mob`.
#[derive(ComponentType, Lift)]
#[component(record)]
struct Mob {
    kind: String,
    #[component(name = "on-fire")]
    on_fire: bool,
    sheared: bool,
    color: Option<String>,
    size: Option<i32>,
}

/// The WIT record `context`.
#[derive(ComponentType, Lift)]
#[component(record)]
struct Context {
    at: Option<(f64, f64, f64)>,
    block: Option<u32>,
    tool: Vec<u8>,
    mob: Option<Mob>,
    killer: Option<String>,
    direct: Option<String>,
    damage: Option<String>,
    #[component(name = "by-player")]
    by_player: bool,
    luck: f32,
    #[component(name = "explosion-radius")]
    explosion_radius: Option<f32>,
}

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
                let asked = Asked {
                    plugin: by.plugin,
                    table: &table,
                    context: &context,
                    seed,
                };
                roll_with(worlds, handle(world), &asked)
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

/// What `roll-with` is asked for.
struct Asked<'a> {
    plugin: &'a str,
    table: &'a str,
    context: &'a Context,
    seed: i64,
}

fn roll_with(worlds: &Worlds, world: Handle, asked: &Asked<'_>) -> Result<Vec<u8>, ContractError> {
    let book = worlds
        .loot_book()
        .ok_or_else(|| failed("this instance has no loot tables"))?;
    let (id, row) = worlds
        .row_of(world)
        .ok_or_else(|| failed("not a live world handle"))?;
    let data = worlds.item_data().map_err(failed)?;
    let context = asked.context;
    let finite = |v: f64| v.is_finite().then_some(v);
    let at = context.at.map(|(x, y, z)| [x, y, z]);
    if at.is_some_and(|at| at.into_iter().any(|v| finite(v).is_none())) {
        return Err(failed("a position is three finite numbers"));
    }
    let radius = context.explosion_radius;
    if !context.luck.is_finite() || radius.is_some_and(|r| !(r.is_finite() && r > 0.0)) {
        return Err(failed("luck is finite, and an explosion radius is above 0"));
    }
    #[expect(clippy::cast_possible_truncation, reason = "a block of a world")]
    let block_at = at.map(|at| at.map(|v| v.floor() as i32));
    let biome = block_at.and_then(|at| worlds.biomes_at(&id, &[at]).first().copied().flatten());
    let registry = worlds.block_registry();
    let block = context
        .block
        .map(|state| {
            let registry = registry.as_deref();
            registry
                .and_then(|r| Some((r.block_name(state)?, r.state(state)?)))
                .ok_or_else(|| failed(format!("no block state {state}")))
        })
        .transpose()?;
    let properties: Vec<(&str, &str)> = block
        .iter()
        .flat_map(|(_, info)| info.properties.iter())
        .map(|(k, v)| (&**k, &**v))
        .collect();
    let held = tool(&data, &context.tool)?;
    let loot = AskedLoot {
        table: asked.table,
        world: &id,
        world_seed: row.seed,
        plugin: asked.plugin,
        seed: asked.seed,
        block: block.map(|(name, _)| (name, properties.as_slice())),
        tool: held.as_ref(),
        mob: context.mob.as_ref().map(|m| AskedMob {
            entity: &m.kind,
            on_fire: m.on_fire,
            sheared: m.sheared,
            color: m.color.as_deref(),
            size: m.size,
        }),
        killer: context.killer.as_deref(),
        direct: context.direct.as_deref(),
        damage: context.damage.as_deref(),
        by_player: context.by_player,
        luck: context.luck,
        explosion_radius: radius,
        biome: biome.and_then(|b| worlds.biome_name(b)),
    };
    let rolled = book.roll_with(loot).map_err(failed)?;
    Ok(packed(&data, &rolled))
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
