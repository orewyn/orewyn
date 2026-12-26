//! The calls of `orewyn:world-gen/structures`, which a generator may provide.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{Built, Snapshot};
use orewyn_shared::world::codec::{
    decode_area, decode_built, decode_found, decode_spawn, encode_chunks, encode_world,
};
use orewyn_shared::world::provider::{Found, Sought, WorldCtx};

use crate::plugin::contracts::generated::orewyn_world_gen_structures::WorldGenStructures;
use crate::plugin::contracts::{ContractError, Handle};

use super::WasmGenerator;

const NO_STRUCTURES: &str = "The generator of this world has no structures";

impl WasmGenerator {
    /// Calls `orewyn:world-gen/structures`; `None` when the plugin does not provide it.
    pub(super) fn search<T>(
        &self,
        world: &WorldCtx,
        f: impl Fn(&dyn WorldGenStructures, Handle, Vec<u8>) -> Result<T, ContractError>,
    ) -> Option<Result<T, String>> {
        let structures = self.bound.get()?.structures.clone()?;
        let about = encode_world(world);
        Some(self.call(world, |_, handle| {
            f(structures.as_ref(), handle, about.clone())
        }))
    }

    pub(super) fn find_one(
        &self,
        world: &WorldCtx,
        sought: Sought<'_>,
        [x, y, z]: [i32; 3],
    ) -> Result<Option<Found>, String> {
        let (biome, name) = match sought {
            Sought::Structure(name) => (false, name),
            Sought::Biome(name) => (true, name),
        };
        let answer = self.search(world, |api, h, about| {
            api.find(h, about, biome, name.to_owned(), x, y, z)
        });
        let bytes = answer.ok_or("The generator of this world cannot be searched")??;
        decode_found(&bytes).map_err(|e| e.to_string())
    }

    pub(super) fn locate_one(
        &self,
        world: &WorldCtx,
        structure: &str,
        [x, y, z]: [i32; 3],
        radius: i32,
    ) -> Result<Option<[i32; 3]>, String> {
        let answer = self.search(world, |api, h, about| {
            api.locate(h, about, structure.to_owned(), x, y, z, radius)
        });
        let bytes = answer.ok_or("the generator of this world has no structures")??;
        let at = decode_spawn(&bytes).map_err(|e| e.to_string())?;
        Ok(at.map(|(x, y, z)| [x, y, z]))
    }

    pub(super) fn area_of(
        &self,
        world: &WorldCtx,
        structure: &str,
        [x, y, z]: [i32; 3],
    ) -> Result<Option<(ChunkPos, ChunkPos)>, String> {
        let answer = self.search(world, |api, h, about| {
            api.place_area(h, about, structure.to_owned(), x, y, z)
        });
        let bytes = answer.ok_or(NO_STRUCTURES)??;
        decode_area(&bytes).map_err(|e| e.to_string())
    }

    pub(super) fn place_one(
        &self,
        world: &WorldCtx,
        structure: &str,
        [x, y, z]: [i32; 3],
        around: &Snapshot,
    ) -> Result<Option<Built>, String> {
        let around = encode_chunks(around.chunks.values().map(AsRef::as_ref));
        let answer = self.search(world, |api, h, about| {
            api.place(h, about, structure.to_owned(), x, y, z, around.clone())
        });
        let bytes = answer.ok_or(NO_STRUCTURES)??;
        decode_built(&bytes).map_err(|e| e.to_string())
    }
}
