//! `vanilla:overworld` as a native provider of `loam:world-gen/api`.
//!
//! One step takes a chunk from `empty` to `carvers`: terrain, surface, carvers and the jittered
//! biomes, from [`TerrainGenerator`]. Features and the fluid step are not here yet; whoever adds
//! them adds steps to the plan and recomputes the heightmaps.

mod convert;
mod spawn;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use loam_world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use loam_world::{BiomeRegistry, BlockRegistry, Chunk, Status, StatusPlan};

use crate::terrain::TerrainGenerator;

thread_local! {
    /// The generators of this worker, by data directory and seed. Each worker owns its own, so
    /// jobs of one tick share no lock and no cache ([ADR 0125](../../../../docs/adr/0125-the-vanilla-overworld-provider.md)).
    static LOCAL: RefCell<BTreeMap<(PathBuf, i64), Rc<TerrainGenerator>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// The `vanilla:overworld` generator.
pub struct VanillaOverworld {
    dir: PathBuf,
    blocks: Arc<BlockRegistry>,
    biomes: BiomeRegistry,
}

impl VanillaOverworld {
    /// A generator over the extracted data in `vanilla_dir` (`data/vanilla/<version>`), mapping
    /// block states and biomes to the IDs of these registries.
    #[must_use]
    pub fn new(vanilla_dir: PathBuf, blocks: Arc<BlockRegistry>, biomes: BiomeRegistry) -> Self {
        Self {
            dir: vanilla_dir,
            blocks,
            biomes,
        }
    }

    /// Runs `f` with this worker's generator for `seed`, making it on first use.
    fn with_terrain<T>(
        &self,
        seed: i64,
        f: impl FnOnce(&TerrainGenerator) -> T,
    ) -> Result<T, String> {
        let key = (self.dir.clone(), seed);
        let terrain = LOCAL.with(|local| -> Result<Rc<TerrainGenerator>, String> {
            if let Some(t) = local.borrow().get(&key) {
                return Ok(Rc::clone(t));
            }
            let made = Rc::new(
                TerrainGenerator::new(&self.dir, seed)
                    .map_err(|e| format!("vanilla:overworld: {e}"))?,
            );
            local.borrow_mut().insert(key, Rc::clone(&made));
            Ok(made)
        })?;
        Ok(f(&terrain))
    }
}

impl VanillaOverworld {
    /// Fills `chunk` with the terrain, biomes and heightmaps of its position.
    fn terrain_into(&self, seed: i64, chunk: &mut Chunk) -> Result<(), String> {
        let (cx, cz) = (chunk.pos.x, chunk.pos.z);
        let (buffer, biomes) = self
            .with_terrain(seed, |t| t.generate_with_biomes(cx, cz))?
            .map_err(|e| format!("vanilla:overworld chunk {cx} {cz}: {e}"))?;
        convert::fill(chunk, &buffer, &biomes, &self.blocks, &self.biomes)?;
        convert::heightmaps(chunk, &self.blocks);
        Ok(())
    }
}

impl WorldGenerator for VanillaOverworld {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        // ponytail: one step to `carvers`, with no neighbours: the terrain of a chunk needs only
        // its own column, and the carving mask reads the data of the chunks around it by
        // recomputing it. Upgrade path: a `features` step with radius 1 when features land.
        StatusPlan::single(Status::Carvers)
    }

    fn generate(
        &self,
        world: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        self.terrain_into(world.seed, &mut chunk)?;
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)> {
        let found = spawn::find(self, world.seed);
        // The search runs once, on the thread that starts the instance and not on a worker:
        // its generator would stay for the life of the process with nothing to make.
        LOCAL.with(|local| local.borrow_mut().remove(&(self.dir.clone(), world.seed)));
        match found {
            Ok(found) => found,
            Err(e) => {
                eprintln!("vanilla:overworld: the spawn search failed: {e}");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
