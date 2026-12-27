//! The [`WorldGenerator`] that a bound plugin generator is.

use crate::plugin::logs::{self, Quote};
use orewyn_shared::world::behaviour::{BlockView, Built, Snapshot};
use orewyn_shared::world::codec::{
    Neighbour, decode_chunk, decode_chunks, decode_spawn, encode_chunk, encode_neighbours,
    encode_world,
};
use orewyn_shared::world::provider::{Found, NeighbourRef, Sought, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkPos, Status, StatusPlan};

use super::WasmGenerator;

/// Gives `made` what `before` holds and the bytes of a chunk do not carry, such as the
/// entities that an earlier step added.
fn keep_unsent(before: Chunk, made: &mut Chunk) {
    made.minecarts = before.minecarts;
    made.boats = before.boats;
    made.placed = before.placed;
    made.entities = before.entities;
    made.claims = before.claims;
    made.data = before.data;
}

impl WasmGenerator {
    /// Calls `generate` of the plugin with the encoded chunks.
    fn step(
        &self,
        world: &WorldCtx,
        chunk: &Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Vec<u8>, String> {
        let bytes = encode_chunk(chunk);
        let near: Vec<Neighbour> = neighbours
            .iter()
            .map(|n| Neighbour {
                dx: n.dx,
                dz: n.dz,
                chunk: encode_chunk(n.chunk),
            })
            .collect();
        let near = encode_neighbours(&near);
        let about = encode_world(world);
        self.call(world, |api, h| {
            api.generate(h, about.clone(), bytes.clone(), status as u8, near.clone())
        })
    }
}

impl WorldGenerator for WasmGenerator {
    fn plugin(&self) -> Option<&str> {
        Some(&self.plugin)
    }

    fn plan(&self, world: &WorldCtx) -> StatusPlan {
        self.call(world, |api, h| api.statuses(h, encode_world(world)))
            .and_then(|b| StatusPlan::decode(&b).map_err(|e| e.to_string()))
            .unwrap_or_else(|e| {
                if let Some(why) = logs::quote(&self.plugin, Quote::Fault, e) {
                    tracing::error!(
                        plugin.id = %self.plugin,
                        exception.message = %why,
                        "the generator gave no plan"
                    );
                }
                StatusPlan::single(Status::Empty)
            })
    }

    fn generate(
        &self,
        world: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let out = self.step(world, &chunk, status, neighbours)?;
        let mut made = decode_chunk(&out).map_err(|e| e.to_string())?;
        keep_unsent(chunk, &mut made);
        (self.take_entities)(&mut made);
        Ok(made)
    }

    fn generate_around(
        &self,
        world: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Vec<Chunk>, String> {
        let out = self.step(world, &chunk, status, neighbours)?;
        let mut made = decode_chunks(&out).map_err(|e| e.to_string())?;
        for after in &mut made {
            let beside = neighbours.iter().map(|n| n.chunk);
            let before = beside.chain([&chunk]).find(|b| b.pos == after.pos);
            let before = before.ok_or("the step gave a chunk that it was not handed")?;
            keep_unsent(before.clone(), after);
            (self.take_entities)(after);
        }
        Ok(made)
    }

    fn animals(&self, world: &WorldCtx) -> bool {
        matches!(
            self.search(world, |api, h, about| api.animals(h, about)),
            Some(Ok(true))
        )
    }

    fn find(
        &self,
        world: &WorldCtx,
        sought: Sought<'_>,
        from: [i32; 3],
    ) -> Result<Option<Found>, String> {
        self.find_one(world, sought, from)
    }

    fn locate_structure(
        &self,
        world: &WorldCtx,
        structure: &str,
        from: [i32; 3],
        radius: i32,
    ) -> Result<Option<[i32; 3]>, String> {
        self.locate_one(world, structure, from, radius)
    }

    fn slow(&self) -> bool {
        true
    }

    fn place_area(
        &self,
        world: &WorldCtx,
        structure: &str,
        at: [i32; 3],
    ) -> Result<Option<(ChunkPos, ChunkPos)>, String> {
        self.area_of(world, structure, at)
    }

    fn place_structure(
        &self,
        _world: &WorldCtx,
        _structure: &str,
        _at: [i32; 3],
        _view: &dyn BlockView,
    ) -> Result<Option<Built>, String> {
        Err("a plugin places a structure from a copy of the chunks".into())
    }

    fn place_copied(
        &self,
        world: &WorldCtx,
        structure: &str,
        at: [i32; 3],
        around: &Snapshot,
    ) -> Result<Option<Built>, String> {
        self.place_one(world, structure, at, around)
    }

    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)> {
        let about = encode_world(world);
        let bytes = self
            .call(world, |api, h| api.spawn(h, about.clone()))
            .ok()?;
        decode_spawn(&bytes).ok().flatten()
    }

    fn dimension_types(&self, world: &WorldCtx) -> Result<Vec<String>, String> {
        let about = encode_world(world);
        let types = self.call(world, |api, h| api.dimension_types(h, about.clone()))?;
        Ok(types.lines().map(str::to_owned).collect())
    }
}
