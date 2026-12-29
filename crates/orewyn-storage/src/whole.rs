//! Storage for formats that keep a whole world in one file: the file is loaded into memory when
//! the world opens and written whole. A format implements [`WorldFile`]; [`WholeWorld`] makes a
//! [`WorldStorage`] of it. The chunks are shared with the running world, and a write of the file
//! works on a snapshot, so that no load or [`WorldStorage::keep`] waits for it
//! ([ADR-3229](../../../docs/adr/ADR-3229-a-whole-file-world-is-written-from-a-snapshot.md)).

use crate::model::saving::Saving;
use crate::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::provider::OldChunks;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset};

use crate::storage::file::{MAX_WORLD, check_size, read_within, write_atomic};

mod image;
mod open;
pub use image::{WorldFile, WorldImage};
use open::{Open, State, lock};

/// A [`WorldStorage`] over a [`WorldFile`]. The `path` setting of a world is the file; a file
/// that does not exist is an empty world, which the first save creates.
///
/// `ponytail:` every write is of the whole file, and the whole world stays in memory. These
/// formats are for small worlds; a large world belongs in a region format.
pub struct WholeWorld<F> {
    format: F,
    worlds: Mutex<BTreeMap<String, Arc<Open>>>,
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

    fn world(&self, id: &str) -> Result<Arc<Open>, String> {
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
            state: Mutex::new(State {
                image,
                unwritten: false,
            }),
            writing: Mutex::new(()),
            read_only,
        };
        lock(&self.worlds).insert(world.to_owned(), Arc::new(open));
        Ok(meta)
    }

    /// Writes the file from a snapshot of the image, which shares its chunks.
    fn write(&self, open: &Open) -> Result<(), String> {
        let _one = lock(&open.writing);
        let image = {
            let mut state = lock(&open.state);
            state.unwritten = false;
            state.image.clone()
        };
        let written = self
            .format
            .encode(&image, &open.dimension)
            .and_then(|bytes| {
                // A file over the limit could not be opened again: keep the old one.
                check_size(bytes.len() as u64, MAX_WORLD)
                    .and_then(|()| write_atomic(&open.path, &bytes))
                    .map_err(|e| format!("{}: {e}", open.path.display()))
            });
        if written.is_err() {
            lock(&open.state).unwritten = true;
        }
        written
    }

    /// [`Self::write`], if the file lacks something that was kept.
    fn write_kept(&self, open: &Open) -> Result<(), String> {
        // Waits for a write that is under way, which may be the one that has it.
        drop(lock(&open.writing));
        if lock(&open.state).unwritten {
            self.write(open)
        } else {
            Ok(())
        }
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
        let shared = self.load_shared(world, chunks)?;
        Ok(shared
            .into_iter()
            .map(|c| c.map(|c| Chunk::clone(&c)))
            .collect())
    }

    fn load_shared(
        &self,
        world: &str,
        chunks: &[ChunkPos],
    ) -> Result<Vec<Option<Arc<Chunk>>>, String> {
        let open = self.world(world)?;
        let state = lock(&open.state);
        Ok(chunks
            .iter()
            .map(|p| state.image.chunks.get(p).cloned())
            .collect())
    }

    fn usable_space(&self, world: &str) -> Option<u64> {
        let open = self.world(world).ok()?;
        crate::storage::file::usable(&open.path)
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        open.writable(world)?;
        open.put(chunks.iter().cloned().map(Arc::new).collect());
        self.write(&open)
    }

    fn save_shared(&self, world: &str, chunks: &[Saving]) -> Result<(), String> {
        self.keep(world, chunks)?;
        self.write(self.world(world)?.as_ref())
    }

    fn keep(&self, world: &str, chunks: &[Saving]) -> Result<(), String> {
        let open = self.world(world)?;
        open.writable(world)?;
        open.put(chunks.iter().map(Saving::shared).collect());
        Ok(())
    }

    fn commit(&self, world: &str) -> Result<(), String> {
        self.write_kept(self.world(world)?.as_ref())
    }

    fn world_ready(
        &self,
        world: &str,
        seed: i64,
        spawn: Option<(i32, i32, i32)>,
        _: &Preset,
    ) -> Result<(), String> {
        let open = self.world(world)?;
        open.writable(world)?;
        let mut state = lock(&open.state);
        if self.format.keeps_meta() && state.image.meta.seed.is_none() {
            state.image.meta = WorldMeta {
                seed: Some(seed),
                spawn,
                spawn_rotation: [0.0; 2],
            };
        }
        Ok(())
    }

    fn chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        let open = self.world(world)?;
        let state = lock(&open.state);
        Ok(state.image.chunks.keys().copied().collect())
    }

    fn losses(&self, chunk: &Chunk) -> Vec<&'static str> {
        self.format.losses(chunk)
    }

    fn unconverted(&self, world: &str) -> Vec<&'static str> {
        match self.world(world) {
            Ok(open) if !lock(&open.state).image.user.is_empty() => vec!["world user data"],
            _ => Vec::new(),
        }
    }

    fn saves_whole(&self) -> bool {
        true
    }

    fn close(&self, world: &str) -> Result<(), String> {
        let Ok(open) = self.world(world) else {
            return Ok(());
        };
        // A world that cannot be written stays open, with what it holds.
        self.write_kept(&open)?;
        lock(&self.worlds).remove(world);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
