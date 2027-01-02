//! The functions of `host:blocks/level` that act on entities: a spawner spawns and counts
//! them, and a dispenser puts a chest on one.

use wasmtime::StoreContextMut;
use wasmtime::component::LinkerInstance;

use super::{WitWorld, level};
use crate::kernel::NaturalSpawn;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::bad;
use crate::plugin::host::host_entities::{living_kind, summon_data};
use crate::plugin::host::host_npcs::pose;

/// `spawn-natural`: the type, the place, the yaw, the NBT and the light limits.
type Spawn = (
    WitWorld,
    String,
    f64,
    f64,
    f64,
    f32,
    Vec<u8>,
    Option<(u8, u8, u8, u8)>,
);

/// `count-entities`: the type and the corners of the box.
type Count = (WitWorld, String, (f64, f64, f64), (f64, f64, f64));

/// Checks what a plugin gives, as `host:entities/write.summon` does.
fn asked(
    (kind, at, yaw): (&str, [f64; 3], f32),
    data: &[u8],
    light: Option<(u8, u8, u8, u8)>,
) -> Result<NaturalSpawn, String> {
    let (feet, [yaw, _]) = pose(at, [yaw, 0.0]).map_err(|e| e.to_string())?;
    let kind = living_kind(kind).map_err(|e| e.to_string())?;
    let data = summon_data(data).map_err(|e| e.to_string())?;
    Ok(NaturalSpawn {
        kind,
        feet,
        yaw,
        nbt: data.map(|d| d.nbt),
        light: light.map(|(low, high, sky_low, sky_high)| [(low, high), (sky_low, sky_high)]),
    })
}

/// Defines one function of the contract.
pub(super) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "spawn-natural" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (world, kind, x, y, z, yaw, data, light): Spawn|
             -> wasmtime::Result<(Result<bool, String>,)> {
                let spawned = asked((&kind, [x, y, z], yaw), &data, light)
                    .and_then(|spawn| level(&store, |l| l.spawn_natural(world.into(), spawn)));
                Ok((spawned,))
            },
        ),
        "count-entities" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (world, kind, min, max): Count|
             -> wasmtime::Result<(Result<u32, String>,)> {
                let name = kind.strip_prefix("minecraft:").unwrap_or(&kind);
                let (min, max) = (<[f64; 3]>::from(min), <[f64; 3]>::from(max));
                let count = level(&store, |l| l.count_entities(world.into(), name, min, max));
                Ok((count,))
            },
        ),
        "chest-mob" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (world, at): (WitWorld, u64)|
             -> wasmtime::Result<(Result<bool, String>,)> {
                Ok((level(&store, |l| l.chest_mob(world.into(), at)),))
            },
        ),
        other => Err(bad(other).into()),
    }
}
