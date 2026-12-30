//! The facts that a plugin gives a roll, a test or a change, read with its world.

use orewyn_shared::world::BlockPos;
use std::sync::Arc;

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::loot::{AskedBlock, AskedLoot, AskedMob, LootBook, Named};
use wasmtime::component::{ComponentType, Lift};

use super::tool;
use crate::kernel::Worlds;
use crate::model::item::ItemData;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;

/// The WIT record `mob`.
#[derive(ComponentType, Lift)]
#[component(record)]
pub(super) struct Mob {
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
pub(super) struct Context {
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

impl Context {
    /// The block that holds the place of the roll, if the caller names one.
    pub(super) fn block_at(&self) -> Option<[i32; 3]> {
        #[expect(clippy::cast_possible_truncation, reason = "a block of a world")]
        self.at.map(|(x, y, z)| [x, y, z].map(|v| v.floor() as i32))
    }
}

/// What `roll-with` is asked for.
pub(super) struct Asked<'a> {
    pub(super) plugin: &'a str,
    pub(super) table: &'a str,
    pub(super) context: &'a Context,
    pub(super) seed: i64,
}

/// Calls `f` with what `asked` says of a roll, read from `world`. `named` is the file that
/// the roll asks for, if it is no table.
pub(super) fn in_world<T>(
    worlds: &Worlds,
    world: Handle,
    asked: &Asked<'_>,
    named: Option<Named>,
    f: impl FnOnce(&dyn LootBook, &Arc<ItemData>, AskedLoot<'_>) -> Result<T, ContractError>,
) -> Result<T, ContractError> {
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
    let block_at = context.block_at();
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
    let offsets = match named {
        Some(what) => book.offsets(what, asked.table).map_err(failed)?,
        None => Vec::new(),
    };
    let around = around(worlds, &id, registry.as_deref(), block_at, &offsets);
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
        around: &around,
    };
    f(&*book, &data, loot)
}

/// The blocks at `offsets` from `origin` that are loaded.
fn around<'a>(
    worlds: &Worlds,
    world: &str,
    registry: Option<&'a BlockRegistry>,
    origin: Option<[i32; 3]>,
    offsets: &[BlockPos],
) -> Vec<AskedBlock<'a>> {
    let (Some(registry), Some(origin)) = (registry, origin) else {
        return Vec::new();
    };
    let at: Vec<_> = offsets
        .iter()
        .map(
            |&BlockPos {
                 x: dx,
                 y: dy,
                 z: dz,
             }| {
                let [x, y, z] = origin;
                [
                    x.saturating_add(dx),
                    y.saturating_add(dy),
                    z.saturating_add(dz),
                ]
            },
        )
        .collect();
    offsets
        .iter()
        .zip(worlds.blocks_at(world, &at))
        .filter_map(|(&offset, state)| {
            let state = state?;
            let properties = registry.state(state)?.properties.iter();
            Some(AskedBlock {
                offset,
                block: registry.block_name(state)?,
                properties: properties.map(|(k, v)| (&**k, &**v)).collect(),
            })
        })
        .collect()
}
