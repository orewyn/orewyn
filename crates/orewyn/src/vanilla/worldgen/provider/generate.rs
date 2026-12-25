//! [`VanillaGenerator`] as `orewyn:world-gen/api`.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Built};
use orewyn_shared::world::provider::{
    Found, NeighbourRef, OldChunks, Sought, WorldCtx, WorldGenerator,
};
use orewyn_shared::world::{Chunk, Preset, Status, StatusPlan};

use super::{LOCAL, VanillaGenerator, spawn};
use crate::vanilla::worldgen::stem::Stem;

impl WorldGenerator for VanillaGenerator {
    fn dimension_types(&self, world: &WorldCtx) -> Result<Vec<String>, String> {
        self.check_preset(&world.preset)?;
        Ok(vec![self.stem.dimension_type.to_owned()])
    }

    fn use_storage(&self, world: &WorldCtx, storage: Arc<dyn OldChunks>) {
        self.blend(world, storage);
    }

    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        // ponytail: one step with no neighbours: the generator recomputes what it reads of the
        // chunks around. Upgrade path: a `carvers` step, then a `features` step with radius 2,
        // when recomputing terrain across workers costs too much.
        StatusPlan::single(Status::Features)
    }

    fn animals(&self, world: &WorldCtx) -> bool {
        // `FlatLevelSource` places none, and the noise settings of the End disable it.
        !matches!(world.preset, Preset::Flat(_)) && self.stem.id != Stem::END.id
    }

    fn generate(
        &self,
        world: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        if let Some(other) = self.of(world) {
            return other.generate(world, chunk, status, &[]);
        }
        if status >= Status::Features {
            self.decorated_into(world.seed, world.structures, &mut chunk)?;
        } else {
            self.terrain_into(world.seed, world.structures, &mut chunk)?;
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn find(
        &self,
        world: &WorldCtx,
        sought: Sought<'_>,
        from: [i32; 3],
    ) -> Result<Option<Found>, String> {
        if let Some(other) = self.of(world) {
            return other.find(world, sought, from);
        }
        match sought {
            Sought::Structure(name) => self.find_structure(world, name, from),
            Sought::Biome(name) => self.find_biome(world, name, from),
        }
    }

    fn locate_structure(
        &self,
        world: &WorldCtx,
        structure: &str,
        from: [i32; 3],
        radius: i32,
    ) -> Result<Option<[i32; 3]>, String> {
        if let Some(other) = self.of(world) {
            return other.locate_structure(world, structure, from, radius);
        }
        self.locate(world, structure, from, radius)
    }

    fn place_structure(
        &self,
        world: &WorldCtx,
        structure: &str,
        at: [i32; 3],
        view: &dyn BlockView,
    ) -> Result<Option<Built>, String> {
        if let Some(other) = self.of(world) {
            return other.place_structure(world, structure, at, view);
        }
        self.place(world, structure, at, view)
    }

    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)> {
        if let Some(other) = self.of(world) {
            return other.spawn(world);
        }
        let found = spawn::find(self, world);
        // The search runs once, on the thread that starts the instance and not on a worker:
        // its generator would stay for the life of the process with nothing to make.
        let preset = self.preset.clone();
        let key = (
            self.dir.clone(),
            self.stem.id,
            preset,
            world.seed,
            world.structures,
            None,
        );
        LOCAL.with(|local| local.borrow_mut().remove(&key));
        match found {
            Ok(found) => found,
            Err(e) => {
                tracing::error!(
                    minecraft.world.id = %self.stem.id,
                    exception.message = %e,
                    "the spawn search failed"
                );
                None
            }
        }
    }
}
