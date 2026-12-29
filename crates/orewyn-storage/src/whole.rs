//! Storage for formats that keep a whole world in one file: the file is loaded into memory when
//! the world opens and written whole when chunks are saved. A format implements [`WorldFile`];
//! [`WholeWorld`] makes a [`WorldStorage`] of it.

use crate::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::provider::OldChunks;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset};

use crate::storage::file::{MAX_WORLD, check_size, read_within, write_atomic};

/// The content of one world file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldImage {
    /// The chunks, by position.
    pub chunks: BTreeMap<ChunkPos, Chunk>,
    /// Data of the whole world that Orewyn does not understand, written back unchanged.
    pub user: Vec<u8>,
    /// The seed and spawn point, for a format that keeps them.
    pub meta: WorldMeta,
}

/// One whole-world format.
pub trait WorldFile: Send + Sync {
    /// Reads a file. `dimension` is the dimension type of the world.
    ///
    /// # Errors
    ///
    /// Returns a message if the file is invalid, newer than this reader, or does not fit the
    /// dimension.
    fn decode(&self, bytes: &[u8], dimension: &DimensionType) -> Result<WorldImage, String>;

    /// Writes a file.
    ///
    /// # Errors
    ///
    /// Returns a message if the format cannot hold the world.
    fn encode(&self, image: &WorldImage, dimension: &DimensionType) -> Result<Vec<u8>, String>;

    /// What `encode` drops of `chunk`, as [`WorldStorage::losses`].
    fn losses(&self, _chunk: &Chunk) -> Vec<&'static str> {
        Vec::new()
    }

    /// Whether the format keeps the seed and spawn point of [`WorldImage::meta`].
    fn keeps_meta(&self) -> bool {
        false
    }
}

struct Open {
    path: PathBuf,
    dimension: DimensionType,
    image: WorldImage,
    read_only: bool,
}

impl Open {
    fn writable(&self, world: &str) -> Result<(), String> {
        if self.read_only {
            return Err(format!("world `{world}` is open read-only"));
        }
        Ok(())
    }
}

/// A [`WorldStorage`] over a [`WorldFile`]. The `path` setting of a world is the file; a file
/// that does not exist is an empty world, which the first save creates.
///
/// `ponytail:` every save writes the whole file, and the whole world stays in memory. These
/// formats are for small worlds; a large world belongs in a region format.
pub struct WholeWorld<F> {
    format: F,
    worlds: Mutex<BTreeMap<String, Arc<Mutex<Open>>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic in another thread leaves the data as it was written: carry on.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<F: WorldFile> WholeWorld<F> {
    /// A storage of `format`.
    #[must_use]
    pub fn new(format: F) -> Self {
        Self {
            format,
            worlds: Mutex::new(BTreeMap::new()),
        }
    }

    fn world(&self, id: &str) -> Result<Arc<Mutex<Open>>, String> {
        lock(&self.worlds)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` is not open"))
    }

    fn read(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
        read_only: bool,
    ) -> Result<WorldMeta, String> {
        if settings.is_empty() {
            return Err("the world has no `path` setting".into());
        }
        let path = PathBuf::from(settings);
        let image = match read_within(&path, MAX_WORLD) {
            Ok(bytes) => self
                .format
                .decode(&bytes, dimension)
                .map_err(|e| format!("{}: {e}", path.display()))?,
            // Only a world that may be written can start empty.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !read_only => {
                WorldImage::default()
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let meta = image.meta;
        let open = Open {
            path,
            dimension: dimension.clone(),
            image,
            read_only,
        };
        lock(&self.worlds).insert(world.to_owned(), Arc::new(Mutex::new(open)));
        Ok(meta)
    }

    fn write(&self, open: &Open) -> Result<(), String> {
        let bytes = self.format.encode(&open.image, &open.dimension)?;
        // A file over the limit could not be opened again: keep the old one.
        check_size(bytes.len() as u64, MAX_WORLD)
            .and_then(|()| write_atomic(&open.path, &bytes))
            .map_err(|e| format!("{}: {e}", open.path.display()))
    }
}

impl<F: WorldFile> OldChunks for WholeWorld<F> {}

impl<F: WorldFile> WorldStorage for WholeWorld<F> {
    fn open(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        self.read(world, settings, dimension, false)
    }

    fn open_read_only(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        self.read(world, settings, dimension, true)
    }

    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let open = self.world(world)?;
        let open = lock(&open);
        Ok(chunks
            .iter()
            .map(|p| open.image.chunks.get(p).cloned())
            .collect())
    }

    fn usable_space(&self, world: &str) -> Option<u64> {
        let open = self.world(world).ok()?;
        let open = lock(&open);
        crate::storage::file::usable(&open.path)
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        open.writable(world)?;
        for chunk in chunks {
            open.image.chunks.insert(chunk.pos, chunk.clone());
        }
        self.write(&open)
    }

    fn world_ready(
        &self,
        world: &str,
        seed: i64,
        spawn: Option<(i32, i32, i32)>,
        _: &Preset,
    ) -> Result<(), String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        open.writable(world)?;
        if self.format.keeps_meta() && open.image.meta.seed.is_none() {
            open.image.meta = WorldMeta {
                seed: Some(seed),
                spawn,
            };
        }
        Ok(())
    }

    fn chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        let open = self.world(world)?;
        let open = lock(&open);
        Ok(open.image.chunks.keys().copied().collect())
    }

    fn losses(&self, chunk: &Chunk) -> Vec<&'static str> {
        self.format.losses(chunk)
    }

    fn unconverted(&self, world: &str) -> Vec<&'static str> {
        match self.world(world) {
            Ok(open) if !lock(&open).image.user.is_empty() => vec!["world user data"],
            _ => Vec::new(),
        }
    }

    fn world_losses(&self, meta: &WorldMeta, preset: &Preset) -> Vec<&'static str> {
        let keeps = self.format.keeps_meta();
        [
            ("seed", !keeps && meta.seed.is_some()),
            ("spawn point", !keeps && meta.spawn.is_some()),
            ("world preset", *preset != Preset::default()),
        ]
        .into_iter()
        .filter_map(|(what, lost)| lost.then_some(what))
        .collect()
    }

    fn saves_whole(&self) -> bool {
        true
    }

    fn close(&self, world: &str) -> Result<(), String> {
        lock(&self.worlds).remove(world);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
