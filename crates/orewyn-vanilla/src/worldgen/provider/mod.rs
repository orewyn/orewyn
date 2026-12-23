//! The vanilla generators as native providers of `orewyn:world-gen/api`, one for each [`Stem`].
//!
//! One step takes a chunk from `empty` to `features`: terrain, surface, carvers and the jittered
//! biomes from [`TerrainGenerator`], then what the decoration of the chunk and its neighbours
//! writes into it, from [`FeatureWorld`], in the order of `order`. The fluid step is not here yet.
//! With structures on, the terrain adapts around the starts that reach the chunk.

mod convert;
mod decorated;
mod locate;
mod memo;
mod order;
mod spawn;
mod structures;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use orewyn_world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_world::structures::ChunkStructures;
use orewyn_world::{BiomeRegistry, BlockRegistry, Chunk, Compound, Status, StatusPlan};

use crate::worldgen::features::{Decoration, FeatureWorld, PackedChunk};
use crate::worldgen::stem::Stem;
use crate::worldgen::structure::{Catalog, WorldStructures};
use crate::worldgen::terrain::TerrainGenerator;

/// Seed, whether structures shape the terrain, and chunk position.
type Key3 = (i64, bool, (i32, i32));

/// The most undecorated chunks kept, about 60 MB for the overworld.
const KEPT_TERRAIN: usize = 1024;
/// The most decorations kept, about 130 MB: those of an area of about 45 by 45 chunks. One
/// that was dropped is made again, the same, when it is needed.
const KEPT_DECORATIONS: usize = 2048;

/// Data directory, stem ID, seed and whether structures shape the terrain.
type Key = (PathBuf, &'static str, i64, bool);

thread_local! {
    /// The generators of this worker, by [`Key`]. Each worker owns its own, so
    /// jobs of one tick share no lock and no cache ([ADR 0125](../../../../docs/adr/0125-the-vanilla-overworld-provider.md)).
    static LOCAL: RefCell<BTreeMap<Key, Rc<Local>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// What one worker keeps for one seed.
struct Local {
    seed: i64,
    /// The terrain and its decoration.
    world: RefCell<FeatureWorld>,
    /// The structures, in a world that has them; `world` places their pieces.
    structures: Option<Rc<WorldStructures>>,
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
    /// Turns a generated block entity into NBT.
    encode_entity: Option<EncodeBlockEntity>,
    /// Undecorated chunks, shared by the workers: each is read by the decoration of the 9
    /// chunks around it, and its terrain costs far more than keeping it.
    terrain: memo::Memo<Key3, PackedChunk>,
    /// What decorating each chunk changed, shared by the workers, so that a chunk is decorated
    /// once.
    decorations: memo::Memo<Key3, Decoration>,
}

/// Turns a chunk's structure data into the opaque part that storage writes back.
pub type EncodeStructures = fn(&ChunkStructures) -> Vec<u8>;

/// Turns the data of a block entity into the NBT of the chunk model.
pub type EncodeBlockEntity = fn(&Compound) -> Vec<u8>;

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
            encode_entity: None,
            terrain: memo::Memo::new(KEPT_TERRAIN),
            decorations: memo::Memo::new(KEPT_DECORATIONS),
        }
    }

    /// How many chunk decorations this generator has run.
    #[must_use]
    pub fn decorations_made(&self) -> u64 {
        self.decorations.made()
    }

    /// Saves the structure starts and references of each chunk, as `encode` writes them.
    #[must_use]
    pub fn saving_structures(mut self, encode: EncodeStructures) -> Self {
        self.encode = Some(encode);
        self
    }

    /// Keeps the block entities that features fill, as `encode` writes them. A generator
    /// without it leaves them out.
    #[must_use]
    pub fn saving_block_entities(mut self, encode: EncodeBlockEntity) -> Self {
        self.encode_entity = Some(encode);
        self
    }

    fn with_terrain<T>(
        &self,
        seed: i64,
        f: impl FnOnce(&TerrainGenerator) -> T,
    ) -> Result<T, String> {
        self.with_local(seed, false, |local| Ok(f(local.world.borrow().terrain())))?
    }

    /// Runs `f` with this worker's state for `seed`, making it on first use.
    fn with_local<T>(
        &self,
        seed: i64,
        structures: bool,
        f: impl FnOnce(&Local) -> T,
    ) -> Result<T, String> {
        let id = self.stem.id;
        let key = (self.dir.clone(), id, seed, structures);
        let found = LOCAL.with(|local| -> Result<Rc<Local>, String> {
            if let Some(t) = local.borrow().get(&key) {
                return Ok(Rc::clone(t));
            }
            let mut world = FeatureWorld::for_stem(&self.dir, self.stem, seed)
                .map_err(|e| format!("{id}: {e}"))?;
            let structures = self.structures_of(&mut world, structures)?;
            let made = Rc::new(Local {
                seed,
                world: RefCell::new(world),
                structures,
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
        let (buffer, biomes, saved) = self.with_local(seed, structures, |local| {
            let world = local.world.borrow();
            let around = self.shaping(local, world.terrain(), (cx, cz))?;
            world
                .terrain()
                .generate_bearded(cx, cz, around.beard.as_ref())
                .map(|(buffer, biomes)| (buffer, biomes, around.saved))
                .map_err(failed)
        })??;
        convert::fill(chunk, &buffer, &biomes, &self.blocks, &self.biomes)?;
        chunk.prime_heightmaps(&self.blocks);
        chunk.opaque = saved;
        Ok(())
    }
}

impl WorldGenerator for VanillaGenerator {
    fn dimension_types(&self, _: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![self.stem.dimension_type.to_owned()])
    }

    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        // ponytail: one step with no neighbours: the generator recomputes what it reads of the
        // chunks around. Upgrade path: a `carvers` step, then a `features` step with radius 2,
        // when recomputing terrain across workers costs too much.
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        world: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        if status >= Status::Features {
            self.decorated_into(world.seed, world.structures, &mut chunk)?;
        } else {
            self.terrain_into(world.seed, world.structures, &mut chunk)?;
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn locate_structure(
        &self,
        world: &WorldCtx,
        structure: &str,
        from: [i32; 3],
        radius: i32,
    ) -> Result<Option<[i32; 3]>, String> {
        self.locate(world, structure, from, radius)
    }

    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)> {
        let found = spawn::find(self, world);
        // The search runs once, on the thread that starts the instance and not on a worker:
        // its generator would stay for the life of the process with nothing to make.
        let key = (self.dir.clone(), self.stem.id, world.seed, world.structures);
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
