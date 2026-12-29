//! What a number provider reads of the running world besides the facts of the context:
//! command storage and what the environment attributes come from.

use orewyn_model::wire::nbt::Nbt;
use orewyn_model::wire::nbt::path::NbtPath;
use orewyn_shared::world::loot::{AskedEnvironment, AskedLoot, AskedOrigin, StoredNumber};

use super::context::Asked;
use crate::kernel::Worlds;
use crate::model::{compound, storage_id};
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;

/// The number that `path` selects in the command storage `id`, if it selects one number.
/// Storage that cannot be read holds none, as vanilla's empty compound.
pub(super) fn stored(worlds: &Worlds, id: &str, path: &NbtPath) -> Option<StoredNumber> {
    let (namespace, name) = storage_id(id)?;
    let bytes = worlds.command_storage(namespace, name).ok()?;
    let compound = compound(&bytes).ok()?;
    let [tag] = <[Nbt; 1]>::try_from(path.get(&compound)).ok()?;
    Some(match tag {
        Nbt::Byte(v) => StoredNumber::Whole(v.into()),
        Nbt::Short(v) => StoredNumber::Whole(v.into()),
        Nbt::Int(v) => StoredNumber::Whole(v.into()),
        Nbt::Long(v) => StoredNumber::Whole(v),
        Nbt::Float(v) => StoredNumber::Single(v),
        Nbt::Double(v) => StoredNumber::Double(v),
        _ => return None,
    })
}

/// The state of a world that its environment attributes depend on.
pub(super) struct Sky<'a> {
    dimension: String,
    time: u64,
    rain: f32,
    thunder: f32,
    /// The block of the place that the context names, if it names one.
    at: Option<[i32; 3]>,
    world_seed: i64,
    cell_biome: Box<dyn Fn([i32; 3]) -> Option<String> + 'a>,
}

impl<'a> Sky<'a> {
    pub(super) fn read(
        worlds: &'a Worlds,
        world: Handle,
        loot: &AskedLoot<'a>,
        asked: &Asked<'_>,
    ) -> Result<Self, ContractError> {
        let clock = worlds.clock_of(world).map_err(failed)?;
        let levels = worlds.state_of(world).map_err(failed)?.levels;
        let id = loot.world;
        let cell_biome = move |at| {
            let biome = worlds.biomes_at(id, &[at]).first().copied().flatten();
            biome.and_then(|b| worlds.biome_name(b)).map(str::to_owned)
        };
        Ok(Self {
            dimension: clock.dimension,
            time: clock.day,
            rain: levels.rain(),
            thunder: levels.thunder(),
            at: asked.context.block_at(),
            world_seed: loot.world_seed,
            cell_biome: Box::new(cell_biome),
        })
    }

    pub(super) fn asked(&self) -> AskedEnvironment<'_> {
        AskedEnvironment {
            dimension: &self.dimension,
            time: self.time,
            rain: self.rain,
            thunder: self.thunder,
            at: self.at.map(|block| AskedOrigin {
                block,
                cell_biome: &*self.cell_biome,
                world_seed: self.world_seed,
            }),
        }
    }
}
