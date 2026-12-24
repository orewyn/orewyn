//! The storage contract.

use crate::world::chunk::Chunk;
use crate::world::codec::WorldMeta;
use crate::world::dimension::DimensionType;
use crate::world::poi::Point;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;
use crate::world::preset::Preset;

/// A stored chunk that an older version generated. New terrain next to it is blended
/// with it, as vanilla does.
#[derive(Debug, Clone)]
pub struct OldChunk {
    /// The chunk, upgraded.
    pub chunk: Chunk,
    /// The lowest chunk section of its old terrain.
    pub min_section: i32,
    /// The chunk section above the highest one of its old terrain.
    pub max_section: i32,
    /// The surface heights that vanilla saved for it, if it saved any.
    pub heights: Option<Vec<f32>>,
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

    /// Whether `world`, which is open, may hold chunks that
    /// [`old_chunk`](Self::old_chunk) returns. A generator does not blend where it may not.
    fn may_hold_old_chunks(&self, _world: &str) -> bool {
        false
    }

    /// The stored chunk at `pos` if an older version generated it. The default is that
    /// the storage holds no old chunks.
    ///
    /// # Errors
    ///
    /// Returns a message if the chunk cannot be read.
    fn old_chunk(&self, _world: &str, _pos: ChunkPos) -> Result<Option<OldChunk>, String> {
        Ok(None)
    }

    /// Tells storage the surface heights that blending computed for the old chunk at `pos`,
    /// to save them with it: players who dig it later then do not change how new terrain
    /// meets it. `f32::MAX` is a height that is not computed. The default does nothing.
    fn keep_blending_heights(&self, _world: &str, _pos: ChunkPos, _heights: &[f32]) {}

    /// The points of interest of stored chunks, from the storage's index of them. `None`
    /// when it keeps none: the caller then loads the chunks and looks at their blocks.
    fn points_of_interest(
        &self,
        _world: &str,
        _chunks: &[ChunkPos],
    ) -> Option<Result<Vec<Point>, String>> {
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
        _preset: &Preset,
    ) -> Result<(), String> {
        Ok(())
    }

    /// The overworld preset that the storage keeps with the world, which wins over the config.
    /// `None`: it keeps none, or one that orewyn does not generate.
    ///
    /// # Errors
    ///
    /// Returns a message if the world cannot be read.
    fn preset(&self, _world: &str) -> Result<Option<Preset>, String> {
        Ok(None)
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

    /// Whether one `save` should carry all changed chunks, because the format rewrites a
    /// region file whole. Unlike [`Self::saves_whole`], the converter still saves a region at
    /// a time.
    fn rewrites_regions(&self) -> bool {
        false
    }

    /// The bytes that can still be written where `world` is saved, to warn operators before
    /// the disk is full. `None`, the default, when the storage cannot say.
    fn usable_space(&self, _world: &str) -> Option<u64> {
        None
    }

    /// Closes the world and releases its files.
    ///
    /// # Errors
    ///
    /// Returns a message if closing fails.
    fn close(&self, world: &str) -> Result<(), String>;
}
