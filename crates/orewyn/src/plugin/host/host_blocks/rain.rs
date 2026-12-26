//! `host:blocks/read.rain`: whether rain falls on a block, vanilla's `isRainingAt`.

use orewyn_shared::world::HeightmapKind;

use super::failed;
use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Handle, Value};

/// One byte for each position: 1 where rain falls on the block.
pub(super) fn answer(
    worlds: &Worlds,
    world: Handle,
    id: &str,
    at: &[[i32; 3]],
) -> Result<Value, ContractError> {
    let raining = worlds.state_of(world).map_err(failed)?.weather.raining;
    let Some(facts) = worlds.facts().filter(|_| raining) else {
        return Ok(Value::Bytes(vec![0; at.len()]));
    };
    let columns: Vec<[i32; 2]> = at.iter().map(|&[x, _, z]| [x, z]).collect();
    let tops = worlds.heights_at(id, HeightmapKind::MotionBlocking, &columns);
    let biomes = worlds.biomes_at(id, at);
    let rains = at.iter().zip(tops).zip(biomes).map(|((&pos, top), biome)| {
        let under_the_sky = top.is_some_and(|top| top <= pos[1]);
        let name = biome.and_then(|b| worlds.biome_name(b));
        u8::from(under_the_sky && name.is_some_and(|n| facts.rainy(n, pos)))
    });
    Ok(Value::Bytes(rains.collect()))
}
