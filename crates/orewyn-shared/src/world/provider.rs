//! The typed form of the world generation contract, for native generators.
//!
//! The WIT contract carries bytes (see [`crate::world::codec`]). A native generator implements the
//! trait and the kernel calls it without encoding. A WebAssembly generator goes through the
//! contract and the codec.
//!
//! `ponytail:` owned chunks. Upgrade path: borrowed sections when benchmarks ask for them.

use crate::world::behaviour::{BlockView, Built, Snapshot};
use crate::world::chunk::Chunk;
use crate::world::dimension::DimensionType;
use crate::world::pos::{BlockPos, ChunkPos};
use crate::world::prelude::*;
use crate::world::preset::Preset;
use crate::world::status::{Status, StatusPlan, Step};
use alloc::sync::Arc;

mod old;
mod search;
mod tile;

pub use old::{OldChunk, OldChunks};
pub use search::{Found, Sought};
pub use tile::one_by_one;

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
    /// The ID of the world's dimension type, such as `minecraft:overworld`.
    pub dimension: String,
    /// The vanilla preset of an overworld.
    pub preset: Preset,
}

/// `orewyn:world-gen/api`. A generator is pure: its output depends only on the seed, the chunk
/// position, the status and the neighbours. So it is the same on any worker.
pub trait WorldGenerator: Send + Sync {
    /// The ID of the plugin that generates. `None` is for a built-in generator.
    fn plugin(&self) -> Option<&str> {
        None
    }

    /// The steps that the generator can take, with the neighbours each needs.
    fn plan(&self, world: &WorldCtx) -> StatusPlan;

    /// Tells the generator that `world` keeps its chunks in `storage`, so that it can blend
    /// new terrain with the chunks of an older version ([`OldChunks::old_chunk`]).
    /// The default generator does not blend.
    fn use_storage(&self, _world: &WorldCtx, _storage: Arc<dyn OldChunks>) {}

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

    /// [`Self::generate`] for a step that writes its neighbours: the chunk first, then each
    /// neighbour that the step changed. A neighbour keeps its status.
    ///
    /// # Errors
    ///
    /// Returns a message if the step fails.
    fn generate_around(
        &self,
        world: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Vec<Chunk>, String> {
        let made = self.generate(world, chunk, status, neighbours)?;
        Ok(vec![made])
    }

    /// Takes each of `centres` through `step`, which writes its neighbours, in this order.
    /// `region` holds them and the chunks around them. Returns the centres and each other
    /// chunk that changed.
    ///
    /// # Errors
    ///
    /// Returns a message if the step of a chunk fails: then none has taken it.
    fn generate_tile(
        &self,
        world: &WorldCtx,
        region: &[&Chunk],
        centres: &[ChunkPos],
        step: Step,
    ) -> Result<Vec<Chunk>, String> {
        one_by_one(self, world, region, centres, step)
    }

    /// The spawn point, if the generator finds one.
    fn spawn(&self, world: &WorldCtx) -> Option<BlockPos>;

    /// The position of the nearest start of `structure` (`namespace:name`) from `from`, searching
    /// `radius` placement cells in each direction. Returns `None` when there is none in reach or
    /// the world has structures off. It reads nothing of the world: it answers for chunks that were
    /// never generated.
    ///
    /// # Errors
    ///
    /// Returns a message if there is no such structure or the search cannot run. The default
    /// generator has no structures.
    fn locate_structure(
        &self,
        _world: &WorldCtx,
        _structure: &str,
        _from: BlockPos,
        _radius: i32,
    ) -> Result<Option<BlockPos>, String> {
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
        _from: BlockPos,
    ) -> Result<Option<Found>, String> {
        Err("the generator of this world cannot be searched".into())
    }

    /// The blocks of a start of `structure` (`namespace:name`) in the chunk of `at`, placed into
    /// the running world, whatever its biome is, as `/place structure` does. `None` is where the
    /// structure does not start there.
    ///
    /// # Errors
    ///
    /// There is no such structure, or the generator builds none.
    fn place_structure(
        &self,
        _world: &WorldCtx,
        _structure: &str,
        _at: BlockPos,
        _view: &dyn BlockView,
    ) -> Result<Option<Built>, String> {
        Err("The generator of this world has no structures".into())
    }

    /// Whether [`Self::find`], [`Self::place_structure`] and the spawn search can take longer
    /// than a tick, so that a command runs them beside the ticks. Such a generator says with
    /// [`Self::place_area`] which chunks it needs to see to place a structure.
    fn slow(&self) -> bool {
        false
    }

    /// The corners of the chunks that [`Self::place_structure`] of `structure` at `at` reads and
    /// writes. `None` is where no structure starts there. A [`Self::slow`] generator only.
    ///
    /// # Errors
    ///
    /// As [`Self::place_structure`].
    fn place_area(
        &self,
        _world: &WorldCtx,
        _structure: &str,
        _at: BlockPos,
    ) -> Result<Option<(ChunkPos, ChunkPos)>, String> {
        Err("The generator of this world has no structures".into())
    }

    /// [`Self::place_structure`] over the copy of the chunks of [`Self::place_area`], for a
    /// [`Self::slow`] generator.
    ///
    /// # Errors
    ///
    /// As [`Self::place_structure`].
    fn place_copied(
        &self,
        world: &WorldCtx,
        structure: &str,
        at: BlockPos,
        around: &Snapshot,
    ) -> Result<Option<Built>, String> {
        self.place_structure(world, structure, at, around)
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

/// The key of a chunk's entities in the opaque part of a chunk: the `Entities` list of an
/// entity chunk. Storage keeps it, generation adds to it and spawning reads it.
pub const ENTITIES_KEY: &str = "orewyn:entities";
