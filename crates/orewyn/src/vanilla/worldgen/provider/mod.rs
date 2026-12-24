//! The vanilla generators as native providers of `orewyn:world-gen/api`, one for each [`Stem`].
//!
//! One step takes a chunk from `empty` to `features`: terrain, surface, carvers and the jittered
//! biomes from [`TerrainGenerator`], then what the decoration of the chunk and its neighbours
//! writes into it, from [`FeatureWorld`], in the order of `order`. The fluid step is not here yet.
//! With structures on, the terrain adapts around the starts that reach the chunk.

mod bare;
mod convert;
mod decorated;
mod find;
mod locate;
mod memo;
mod order;
mod preset;
mod spawn;
mod structures;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use orewyn_shared::world::provider::{Found, NeighbourRef, Sought, WorldCtx, WorldGenerator};
use orewyn_shared::world::structures::ChunkStructures;
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, Compound, Preset, Status, StatusPlan,
};

use crate::vanilla::worldgen::features::{Decoration, FeatureWorld, PackedChunk};
use crate::vanilla::worldgen::stem::Stem;
use crate::vanilla::worldgen::structure::{Catalog, WorldStructures};
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// Seed, whether structures shape the terrain, and chunk position.
type Key3 = (i64, bool, (i32, i32));

/// The most undecorated chunks kept, about 60 MB for the overworld.
const KEPT_TERRAIN: usize = 1024;
/// The most decorations kept, about 130 MB: those of an area of about 45 by 45 chunks. One
/// that was dropped is made again, the same, when it is needed.
const KEPT_DECORATIONS: usize = 2048;

/// Data directory, stem ID, preset, seed and whether structures shape the terrain.
type Key = (PathBuf, &'static str, Preset, i64, bool);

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
    /// The preset of the worlds that this generator serves; [`Self::of`] picks it.
    preset: Preset,
    /// The generators of the other presets, made on first use.
    presets: Mutex<BTreeMap<Preset, Arc<VanillaGenerator>>>,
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
            preset: Preset::Normal,
            presets: Mutex::default(),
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
        let key = (self.dir.clone(), id, self.preset.clone(), seed, structures);
        let found = LOCAL.with(|local| -> Result<Rc<Local>, String> {
            if let Some(t) = local.borrow().get(&key) {
                return Ok(Rc::clone(t));
            }
            let mut world = FeatureWorld::for_preset(&self.dir, self.stem, seed, &self.preset)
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

impl WorldGenerator for VanillaGenerator {
    fn dimension_types(&self, world: &WorldCtx) -> Result<Vec<String>, String> {
        self.check_preset(&world.preset)?;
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
        );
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
