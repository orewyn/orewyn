//! The vanilla generators as native providers of `loam:world-gen/api`, one for each [`Stem`].
//!
//! One step takes a chunk from `empty` to `carvers`: terrain, surface, carvers and the jittered
//! biomes, from [`TerrainGenerator`]. Features and the fluid step are not here yet; whoever adds
//! them adds steps to the plan and recomputes the heightmaps.
//! With structures on, the terrain adapts around the starts that reach the chunk.

mod convert;
mod spawn;
mod structures;

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use loam_world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use loam_world::structures::ChunkStructures;
use loam_world::{BiomeRegistry, BlockRegistry, Chunk, Status, StatusPlan};

use crate::stem::Stem;
use crate::structure::{Catalog, WorldStructures};
use crate::terrain::TerrainGenerator;

type Key = (PathBuf, &'static str, i64);

thread_local! {
    /// The generators of this worker, by data directory, stem ID and seed. Each worker owns its own, so
    /// jobs of one tick share no lock and no cache ([ADR 0125](../../../../docs/adr/0125-the-vanilla-overworld-provider.md)).
    static LOCAL: RefCell<BTreeMap<Key, Rc<Local>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// What one worker keeps for one seed.
struct Local {
    terrain: TerrainGenerator,
    /// Made on first use by a world with structures.
    structures: OnceCell<WorldStructures>,
}

/// The generator of one stem, such as `vanilla:overworld`.
pub struct VanillaGenerator {
    stem: Stem,
    dir: PathBuf,
    blocks: Arc<BlockRegistry>,
    biomes: BiomeRegistry,
    /// The structure data, read once and shared by the workers.
    catalog: OnceLock<Result<Arc<Catalog>, String>>,
    /// Turns a chunk's structure data into its opaque part.
    encode: Option<EncodeStructures>,
}

/// Turns a chunk's structure data into the opaque part that storage writes back.
pub type EncodeStructures = fn(&ChunkStructures) -> Vec<u8>;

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
            catalog: OnceLock::new(),
            encode: None,
        }
    }

    /// Saves the structure starts and references of each chunk, as `encode` writes them.
    #[must_use]
    pub fn saving_structures(mut self, encode: EncodeStructures) -> Self {
        self.encode = Some(encode);
        self
    }

    fn with_terrain<T>(
        &self,
        seed: i64,
        f: impl FnOnce(&TerrainGenerator) -> T,
    ) -> Result<T, String> {
        self.with_local(seed, |local| f(&local.terrain))
    }

    /// Runs `f` with this worker's generator for `seed`, making it on first use.
    fn with_local<T>(&self, seed: i64, f: impl FnOnce(&Local) -> T) -> Result<T, String> {
        let id = self.stem.id;
        let key = (self.dir.clone(), id, seed);
        let found = LOCAL.with(|local| -> Result<Rc<Local>, String> {
            if let Some(t) = local.borrow().get(&key) {
                return Ok(Rc::clone(t));
            }
            let made = Rc::new(Local {
                terrain: TerrainGenerator::for_stem(&self.dir, self.stem, seed)
                    .map_err(|e| format!("{id}: {e}"))?,
                structures: OnceCell::new(),
            });
            local.borrow_mut().insert(key, Rc::clone(&made));
            Ok(made)
        })?;
        Ok(f(&found))
    }
}

impl VanillaGenerator {
    /// Fills `chunk` with the terrain, biomes and heightmaps of its position.
    fn terrain_into(&self, seed: i64, structures: bool, chunk: &mut Chunk) -> Result<(), String> {
        let (cx, cz) = (chunk.pos.x, chunk.pos.z);
        let failed = |e| format!("{} chunk {cx} {cz}: {e}", self.stem.id);
        let (buffer, biomes, saved) = self.with_local(seed, |local| {
            let around = if structures && self.stem.id == Stem::OVERWORLD.id {
                self.around(local, (cx, cz))?
            } else {
                structures::Around::default()
            };
            local
                .terrain
                .generate_bearded(cx, cz, around.beard.as_ref())
                .map(|(buffer, biomes)| (buffer, biomes, around.saved))
                .map_err(failed)
        })??;
        convert::fill(chunk, &buffer, &biomes, &self.blocks, &self.biomes)?;
        convert::heightmaps(chunk, &self.blocks);
        chunk.opaque = saved;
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
        self.terrain_into(world.seed, world.structures, &mut chunk)?;
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)> {
        let found = spawn::find(self, world);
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
