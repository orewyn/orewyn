//! The typed form of the three engine contracts, for native providers.
//!
//! The WIT contracts carry bytes (see [`crate::world::codec`]); a native provider implements these
//! traits and the kernel calls them without encoding. A WebAssembly provider goes through the
//! contract and the codec. Generation, storage and light code depend on these traits and on this
//! crate, not on each other.
//!
//! `ponytail:` owned chunks. Upgrade path: borrowed sections when benchmarks ask for them.

use crate::world::behaviour::Pos;
use crate::world::chunk::Chunk;
use crate::world::dimension::DimensionType;
use crate::world::light::{ChunkLight, LightSection};
use crate::world::prelude::*;
use crate::world::preset::Preset;
use crate::world::status::{Status, StatusPlan};
use alloc::sync::Arc;

mod storage;
mod upgrade;
pub use storage::{OldChunk, WorldStorage};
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
    /// The vanilla preset of an overworld, which only `vanilla:overworld` reads.
    pub preset: Preset,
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

    /// Tells the generator that `world` keeps its chunks in `storage`, so that it can blend
    /// new terrain with the chunks of an older version ([`WorldStorage::old_chunk`]).
    /// The default generator does not blend.
    fn use_storage(&self, _world: &WorldCtx, _storage: Arc<dyn WorldStorage>) {}

    /// Whether a new chunk of `world` comes with the animals of its biome, which the
    /// spawning of the world places.
    fn animals(&self, _world: &WorldCtx) -> bool {
        false
    }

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

/// The kind of data that [`WorldUpgrader::upgrade`] takes: a chunk.
pub const UPGRADE_CHUNK: &str = "chunk";
/// The root compound of `level.dat`.
pub const UPGRADE_LEVEL: &str = "level.dat";
/// One block entity.
pub const UPGRADE_BLOCK_ENTITY: &str = "block-entity";
/// One chunk of an entity file: `DataVersion`, `Position` and `Entities`.
pub const UPGRADE_ENTITIES: &str = "entities";

/// The key of a chunk's entities in the opaque part of a chunk: the `Entities` list of an
/// entity chunk. Storage keeps it, generation adds to it and spawning reads it.
pub const ENTITIES_KEY: &str = "orewyn:entities";
/// The oldest `DataVersion` that is upgraded: 1.18.
pub const UPGRADE_OLDEST: i32 = 2860;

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

    /// The light levels that the state takes from what passes it, 0 to 15. A beacon's beam
    /// stops at 15.
    fn dampening(&self, _state: u32) -> u8 {
        0
    }
}
