//! The typed form of the three engine contracts, for native providers.
//!
//! The WIT contracts carry bytes (see [`crate::codec`]); a native provider implements these
//! traits and the kernel calls them without encoding. A WebAssembly provider goes through the
//! contract and the codec. Generation, storage and light code depend on these traits and on this
//! crate, not on each other.
//!
//! `ponytail:` owned chunks. Upgrade path: borrowed sections when benchmarks ask for them.

use crate::behaviour::Pos;
use crate::chunk::Chunk;
use crate::codec::WorldMeta;
use crate::dimension::DimensionType;
use crate::light::{ChunkLight, LightSection};
use crate::pos::ChunkPos;
use crate::prelude::*;
use crate::status::{Status, StatusPlan};

mod upgrade;
pub use upgrade::WorldUpgrader;

/// A neighbour chunk, with its offset from the chunk that is made.
#[derive(Debug, Clone, Copy)]
pub struct NeighbourRef<'a> {
    /// Chunk offset in x.
    pub dx: i8,
    /// Chunk offset in z.
    pub dz: i8,
    /// The chunk.
    pub chunk: &'a Chunk,
}

/// What a provider is asked for one world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldCtx {
    /// The world ID, `namespace:name`.
    pub world: String,
    /// The world seed, after storage and config have agreed on it.
    pub seed: i64,
    /// Whether the world has structures (its `structures` config key).
    pub structures: bool,
}

/// What a search looks for: an ID (`namespace:name`), or a tag written with `#`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sought<'a> {
    /// A structure.
    Structure(&'a str),
    /// A biome.
    Biome(&'a str),
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The ID of the structure or biome, which a tag does not say.
    pub id: String,
    /// Where it is.
    pub at: [i32; 3],
}

/// `orewyn:world-gen/api`. A generator is pure: its output depends only on the seed, the chunk
/// position, the status and the neighbours, so it is the same on any worker.
pub trait WorldGenerator: Send + Sync {
    /// The steps that the generator can take, with the neighbours each needs.
    fn plan(&self, world: &WorldCtx) -> StatusPlan;

    /// Takes `chunk` (at the status before) to `status`.
    ///
    /// # Errors
    ///
    /// Returns a message if the step fails.
    fn generate(
        &self,
        world: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String>;

    /// The spawn point, if the generator finds one.
    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)>;

    /// `findNearestMapStructure`: the position of the nearest start of `structure`
    /// (`namespace:name`) from `from`, searching `radius` placement cells in each direction, or
    /// `None` when there is none in reach or the world has structures off. It reads nothing of
    /// the world: it answers for chunks that were never generated.
    ///
    /// # Errors
    ///
    /// Returns a message if there is no such structure or the search cannot run. The default
    /// generator has no structures.
    fn locate_structure(
        &self,
        _world: &WorldCtx,
        _structure: &str,
        _from: [i32; 3],
        _radius: i32,
    ) -> Result<Option<[i32; 3]>, String> {
        Err("the generator of this world has no structures".into())
    }

    /// What `/locate` answers: the nearest structure or biome that `sought` means, within
    /// vanilla's reach of the command, or `None`. Like [`Self::locate_structure`] it reads
    /// nothing of the world.
    ///
    /// # Errors
    ///
    /// There is no such structure, biome or tag, or the search cannot run.
    fn find(
        &self,
        _world: &WorldCtx,
        _sought: Sought<'_>,
        _from: [i32; 3],
    ) -> Result<Option<Found>, String> {
        Err("the generator of this world cannot be searched".into())
    }

    /// The IDs of the dimension types that the generator can fill. The default is the overworld.
    ///
    /// # Errors
    ///
    /// Returns a message if the generator cannot say.
    fn dimension_types(&self, _world: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![DimensionType::OVERWORLD.to_owned()])
    }
}

/// Checks that `generator` fills the dimension type of a world.
///
/// # Errors
///
/// Names the world, the generator and the types that it supports.
pub fn check_dimension(
    generator: &dyn WorldGenerator,
    id: &str,
    world: &WorldCtx,
    dimension_type: &str,
) -> Result<(), String> {
    let types = generator.dimension_types(world)?;
    if types.iter().any(|t| t == dimension_type) {
        return Ok(());
    }
    Err(format!(
        "world `{}` has `type = \"{dimension_type}\"`, but its generator `{id}` supports only {}",
        world.world,
        types.join(", ")
    ))
}

/// `orewyn:world-storage/api`.
pub trait WorldStorage: Send + Sync {
    /// Opens the world with the settings string of the config (`path`), for the dimension of
    /// the world.
    ///
    /// # Errors
    ///
    /// Returns a message if the world cannot be opened.
    fn open(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String>;

    /// Opens a world to read it only, as a template is read: nothing is created, written or
    /// locked, and [`WorldStorage::save`] fails on it. The default refuses.
    ///
    /// # Errors
    ///
    /// Returns a message if the storage cannot open read-only or the world cannot be opened.
    fn open_read_only(
        &self,
        _world: &str,
        _settings: &str,
        _dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        Err("this storage cannot open a world read-only".into())
    }

    /// Loads chunks; `None` for a chunk that is not stored.
    ///
    /// # Errors
    ///
    /// Returns a message if a chunk cannot be read, for example one of another `DataVersion`.
    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String>;

    /// The Nether portal blocks of stored chunks, from the storage's index of them. `None`
    /// when it keeps none: the caller then loads the chunks and looks at their blocks.
    fn portals(&self, _world: &str, _chunks: &[ChunkPos]) -> Option<Result<Vec<[i32; 3]>, String>> {
        None
    }

    /// Saves chunks.
    ///
    /// # Errors
    ///
    /// Returns a message if a chunk cannot be written.
    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String>;

    /// Tells storage the seed and spawn point that the world runs with, after the config, storage
    /// and the generator agreed on them. A storage that opened a world with no seed keeps them for
    /// the next start. The default does nothing.
    ///
    /// # Errors
    ///
    /// Returns a message if the world cannot keep them.
    fn world_ready(
        &self,
        _world: &str,
        _seed: i64,
        _spawn: Option<(i32, i32, i32)>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Every stored chunk of the world, for the converter. The contract has no such call, so a
    /// provider that is a plugin cannot be converted from.
    ///
    /// # Errors
    ///
    /// Returns a message if the provider cannot list its chunks. The default cannot.
    fn chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        Err(format!(
            "the storage of world `{world}` cannot list its chunks"
        ))
    }

    /// What `save` would drop of `chunk` because the format has no place for it, for the report of
    /// the converter. The default drops nothing.
    fn losses(&self, _chunk: &Chunk) -> Vec<&'static str> {
        Vec::new()
    }

    /// What the open `world` holds outside its chunks, which a conversion therefore does not
    /// carry over, for the report of the converter. The default holds nothing.
    fn unconverted(&self, _world: &str) -> Vec<&'static str> {
        Vec::new()
    }

    /// Whether one `save` should carry the whole world, because the format rewrites one file.
    /// A region format takes the chunks of one region at a time.
    fn saves_whole(&self) -> bool {
        false
    }

    /// Closes the world and releases its files.
    ///
    /// # Errors
    ///
    /// Returns a message if closing fails.
    fn close(&self, world: &str) -> Result<(), String>;
}

/// The kind of data that [`WorldUpgrader::upgrade`] takes: a chunk.
pub const UPGRADE_CHUNK: &str = "chunk";
/// The root compound of `level.dat`.
pub const UPGRADE_LEVEL: &str = "level.dat";
/// One block entity.
pub const UPGRADE_BLOCK_ENTITY: &str = "block-entity";

/// `orewyn:lighting/api`.
pub trait Lighting: Send + Sync {
    /// The light of `chunk`, with its neighbours at `features` or higher.
    ///
    /// # Errors
    ///
    /// Returns a message if the light cannot be calculated.
    fn light(
        &self,
        world: &WorldCtx,
        chunk: &Chunk,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String>;

    /// The light that differs after `changed`. `chunks` have the new blocks and the old light.
    fn update(&self, chunks: &[&Chunk], changed: &[Pos]) -> Vec<LightSection>;

    /// Whether a change from the state `old` to `new` can change light; yes if unsure.
    fn changes_light(&self, _old: u32, _new: u32) -> bool {
        true
    }
}
