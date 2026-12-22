//! The vanilla generators as native providers of `loam:world-gen/api`, one for each [`Stem`].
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

use crate::stem::Stem;
use crate::terrain::TerrainGenerator;

type Key = (PathBuf, &'static str, i64);

thread_local! {
    /// The generators of this worker, by data directory, stem ID and seed. Each worker owns its own, so
    /// jobs of one tick share no lock and no cache ([ADR 0125](../../../../docs/adr/0125-the-vanilla-overworld-provider.md)).
    static LOCAL: RefCell<BTreeMap<Key, Rc<TerrainGenerator>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// The generator of one stem, such as `vanilla:overworld`.
pub struct VanillaGenerator {
    stem: Stem,
    dir: PathBuf,
    blocks: Arc<BlockRegistry>,
    biomes: BiomeRegistry,
}

/// `vanilla:overworld`, the generator that [`VanillaGenerator::new`] makes.
pub type VanillaOverworld = VanillaGenerator;

impl VanillaGenerator {
    /// The overworld generator over the extracted data in `vanilla_dir` (`data/vanilla/<version>`),
    /// mapping block states and biomes to the IDs of these registries.
    #[must_use]
    pub fn new(vanilla_dir: PathBuf, blocks: Arc<BlockRegistry>, biomes: BiomeRegistry) -> Self {
        Self::for_stem(Stem::OVERWORLD, vanilla_dir, blocks, biomes)
    }

    /// The generator of `stem`.
    #[must_use]
    pub fn for_stem(
        stem: Stem,
        vanilla_dir: PathBuf,
        blocks: Arc<BlockRegistry>,
        biomes: BiomeRegistry,
    ) -> Self {
        Self {
            stem,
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
        let id = self.stem.id;
        let key = (self.dir.clone(), id, seed);
        let terrain = LOCAL.with(|local| -> Result<Rc<TerrainGenerator>, String> {
            if let Some(t) = local.borrow().get(&key) {
                return Ok(Rc::clone(t));
            }
            let made = Rc::new(
                TerrainGenerator::for_stem(&self.dir, self.stem, seed)
                    .map_err(|e| format!("{id}: {e}"))?,
            );
            local.borrow_mut().insert(key, Rc::clone(&made));
            Ok(made)
        })?;
        Ok(f(&terrain))
    }
}

impl VanillaGenerator {
    /// Fills `chunk` with the terrain, biomes and heightmaps of its position.
    fn terrain_into(&self, seed: i64, chunk: &mut Chunk) -> Result<(), String> {
        let (cx, cz) = (chunk.pos.x, chunk.pos.z);
        let (buffer, biomes) = self
            .with_terrain(seed, |t| t.generate_with_biomes(cx, cz))?
            .map_err(|e| format!("{} chunk {cx} {cz}: {e}", self.stem.id))?;
        convert::fill(chunk, &buffer, &biomes, &self.blocks, &self.biomes)?;
        convert::heightmaps(chunk, &self.blocks);
        Ok(())
    }
}

impl WorldGenerator for VanillaGenerator {
    fn dimension_types(&self, _: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![self.stem.dimension_type.to_owned()])
    }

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
        let key = (self.dir.clone(), self.stem.id, world.seed);
        LOCAL.with(|local| local.borrow_mut().remove(&key));
        match found {
            Ok(found) => found,
            Err(e) => {
                eprintln!("{}: the spawn search failed: {e}", self.stem.id);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
