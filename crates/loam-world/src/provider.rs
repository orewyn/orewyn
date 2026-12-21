//! The typed form of the three engine contracts, for native providers.
//!
//! The WIT contracts carry bytes (see [`crate::codec`]); a native provider implements these
//! traits and the kernel calls them without encoding. A WebAssembly provider goes through the
//! contract and the codec. Generation, storage and light code depend on these traits and on this
//! crate, not on each other.
//!
//! `ponytail:` the traits take and return owned chunks. Upgrade path: borrowed sections when the
//! benchmarks show the copy costs more than it saves.

use crate::chunk::Chunk;
use crate::codec::WorldMeta;
use crate::light::ChunkLight;
use crate::pos::ChunkPos;
use crate::prelude::*;
use crate::status::{Status, StatusPlan};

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
}

/// `loam:world-gen/api`. A generator is pure: its output depends only on the seed, the chunk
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
}

/// `loam:world-storage/api`.
pub trait WorldStorage: Send + Sync {
    /// Opens the world with the settings string of the config (`path`).
    ///
    /// # Errors
    ///
    /// Returns a message if the world cannot be opened.
    fn open(&self, world: &str, settings: &str) -> Result<WorldMeta, String>;

    /// Opens a world to read it only, as a template is read: nothing is created, written or
    /// locked, and [`WorldStorage::save`] fails on it. The default refuses.
    ///
    /// # Errors
    ///
    /// Returns a message if the storage cannot open read-only or the world cannot be opened.
    fn open_read_only(&self, _world: &str, _settings: &str) -> Result<WorldMeta, String> {
        Err("this storage cannot open a world read-only".into())
    }

    /// The positions of every stored chunk of an open world. The default refuses.
    ///
    /// # Errors
    ///
    /// Returns a message if the storage cannot list its chunks.
    fn stored_chunks(&self, _world: &str) -> Result<Vec<ChunkPos>, String> {
        Err("this storage cannot list its chunks".into())
    }

    /// Loads chunks; `None` for a chunk that is not stored.
    ///
    /// # Errors
    ///
    /// Returns a message if a chunk cannot be read, for example one of another `DataVersion`.
    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String>;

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

/// `loam:world-upgrade/api`: turns data of an older `DataVersion` into the current format.
pub trait WorldUpgrader: Send + Sync {
    /// Upgrades one compound that `data_version` wrote. `nbt` and the result are network NBT
    /// (a compound with no root name); `kind` is one of the `UPGRADE_*` constants.
    ///
    /// # Errors
    ///
    /// Returns a message if the data is older than the provider reads, or a step fails.
    fn upgrade(&self, kind: &str, data_version: i32, nbt: &[u8]) -> Result<Vec<u8>, String>;
}

/// `loam:lighting/api`.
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
}
