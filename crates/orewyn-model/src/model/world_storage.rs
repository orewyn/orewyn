//! World storage: the trait between the kernel and the built-in storages
//! ([ADR-0478](../../../../docs/adr/ADR-0478-world-storage-lives-in-the-instance.md)).

use orewyn_shared::world::Chunk;
use orewyn_shared::world::poi::Point;
use orewyn_shared::world::preset::Preset;
use orewyn_shared::world::provider::OldChunks;
use orewyn_shared::world::{ChunkPos, DimensionType};

/// What a storage knows about a world when it opens: the seed and the spawn point it kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldMeta {
    /// The seed that storage keeps (in `level.dat`), if it has one.
    pub seed: Option<i64>,
    /// The spawn point that storage keeps, if it has one.
    pub spawn: Option<(i32, i32, i32)>,
}

/// Keeps the chunks of worlds between runs: what `vanilla:anvil`, `linear:storage`,
/// `slime:storage` and `polar:storage` are. It is internal to the instance and no contract
/// ([ADR-0476](../../../../docs/adr/ADR-0476-storage-is-not-a-plugin-contract.md)). The old
/// chunks that a generator blends with are its supertrait, [`OldChunks`].
pub trait WorldStorage: OldChunks {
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

    /// The points of interest of stored chunks, from the storage's index of them. `None`
    /// when it keeps none: the caller then loads the chunks and looks at their blocks.
    fn points_of_interest(
        &self,
        _world: &str,
        _chunks: &[ChunkPos],
    ) -> Option<Result<Vec<Point>, String>> {
        None
    }

    /// Saves chunks, and returns when they are on disk. It may drop what
    /// [`WorldStorage::losses`] names, also a whole chunk. A format that writes one file for a
    /// world or a region replaces that file whole, so a crash or an error leaves the old one.
    /// One call that writes several files is not atomic across them.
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
    /// `None`: it keeps none, or one that Orewyn does not generate.
    ///
    /// # Errors
    ///
    /// Returns a message if the world cannot be read.
    fn preset(&self, _world: &str) -> Result<Option<Preset>, String> {
        Ok(None)
    }

    /// Every stored chunk of the world, for the converter.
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

    /// What the storage cannot keep of the world data that [`WorldStorage::world_ready`] gives
    /// it, for the report of the converter. The default keeps all of it.
    fn world_losses(&self, _meta: &WorldMeta, _preset: &Preset) -> Vec<&'static str> {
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
