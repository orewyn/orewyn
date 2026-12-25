//! The vanilla generators as native providers of `orewyn:world-gen/api`, one for each [`Stem`].
//!
//! One step takes a chunk from `empty` to `features`: terrain, surface, carvers and the jittered
//! biomes from [`TerrainGenerator`], then what the decoration of the chunk and its neighbours
//! writes into it, from [`FeatureWorld`], in the order of `order`. The fluid step is not here yet.
//! With structures on, the terrain adapts around the starts that reach the chunk.

mod bare;
mod convert;
mod decorated;
mod entities;
mod find;
mod generate;
mod half_made;
mod locate;
mod memo;
mod order;
mod place;
mod preset;
mod spawn;
mod structures;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use orewyn_shared::world::structures::ChunkStructures;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Compound, Preset, SavedPlaced};

use crate::vanilla::worldgen::blending::OldTerrain;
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

/// Data directory, stem ID, preset, seed, whether structures shape the terrain, and the
/// old chunks that it blends with, by their address: two worlds of one ID are two sets of
/// chunks. What is kept holds its chunks, so the address is not given out again.
type Key = (PathBuf, &'static str, Preset, i64, bool, Option<usize>);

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
    /// Turns the NBT of a template entity into the chunk model.
    read_entity: Option<ReadPlacedEntity>,
    keep_entities: Option<KeepEntities>,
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
    /// The generators of the worlds that keep their chunks in a storage, by world ID, which
    /// blend new terrain with the old chunks there.
    blended: Mutex<BTreeMap<String, Arc<VanillaGenerator>>>,
    /// The old chunks that this generator blends with.
    old: Option<Arc<OldTerrain>>,
}

/// Turns a chunk's structure data into the opaque part that storage writes back.
pub type EncodeStructures = fn(&ChunkStructures) -> Vec<u8>;

/// Turns the data of a block entity into the NBT of the chunk model.
pub type EncodeBlockEntity = fn(&Compound) -> Vec<u8>;

/// Reads the network NBT of a placed entity into the chunk model.
pub type ReadPlacedEntity = fn(&[u8]) -> Option<SavedPlaced>;

/// Adds the data of entities to the entity list in the opaque part of a chunk.
pub type KeepEntities = fn(&mut Vec<u8>, &[Vec<u8>]) -> Result<(), String>;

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
            read_entity: None,
            keep_entities: None,
            terrain: memo::Memo::new(KEPT_TERRAIN),
            decorations: memo::Memo::new(KEPT_DECORATIONS),
            preset: Preset::Normal,
            presets: Mutex::default(),
            blended: Mutex::default(),
            old: None,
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

    /// Keeps the block entities that features fill, and the chest minecarts and item frames of
    /// structures, as `encode` writes their data. A generator without it leaves them out.
    #[must_use]
    pub fn saving_block_entities(mut self, encode: EncodeBlockEntity) -> Self {
        self.encode_entity = Some(encode);
        self
    }

    /// Keeps the mobs of structure templates in their chunks, with `keep`.
    #[must_use]
    pub fn keeping_mobs(mut self, keep: KeepEntities) -> Self {
        self.keep_entities = Some(keep);
        self
    }

    /// Keeps the armour stands of structure templates, as `read` reads their data. It needs
    /// [`Self::saving_block_entities`] too.
    #[must_use]
    pub fn placing_entities(mut self, read: ReadPlacedEntity) -> Self {
        self.read_entity = Some(read);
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
        let key = (
            self.dir.clone(),
            id,
            self.preset.clone(),
            seed,
            structures,
            self.old.as_ref().map(|old| Arc::as_ptr(old).addr()),
        );
        let found = LOCAL.with(|local| -> Result<Rc<Local>, String> {
            if let Some(t) = local.borrow().get(&key) {
                return Ok(Rc::clone(t));
            }
            let old = self.old.clone();
            let mut world = FeatureWorld::for_world(&self.dir, self.stem, seed, &self.preset, old)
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

#[cfg(test)]
mod tests;
