//! `vanilla:anvil`: the storage provider for the world storage contract.

use crate::model::saving::{Held, Saving};
use crate::model::world_storage::{WorldMeta, WorldStorage};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use orewyn_shared::world::poi::Point;
use orewyn_shared::world::provider::{OldChunk, OldChunks};
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset};

use crate::container::RegionFormat;
use crate::convert::ChunkCodec;
use crate::lock::SessionLock;
use crate::read_only::writable;
use crate::region::RegionFile;
use crate::sidecar::Sidecars;
use crate::upgrade::Upgrade;
use crate::world::{Regions, WorldFolder};

mod kept;
mod old;
mod old_regions;
mod opening;
mod saving;
#[cfg(test)]
mod tests;
mod upgrading;

/// One open world. The threads that load and save it share it: each region file has a lock of
/// its own, and so does the little else that changes.
struct Open {
    folder: WorldFolder,
    regions: Regions,
    sidecars: Sidecars,
    /// The codec with the height of this world's dimension.
    codec: ChunkCodec,
    /// Whether this is the overworld, which owns the spawn point of `level.dat`.
    overworld: bool,
    seed: Option<i64>,
    /// The blending data to save with old chunks.
    blending: Mutex<kept::KeptBlending>,
    old_regions: old_regions::OldRegions,
    /// Held from the read of `level.dat` to its write.
    level: Mutex<()>,
    /// `None` for a world opened read-only, which also refuses writes.
    lock: Option<Arc<SessionLock>>,
}

/// Reads and writes worlds in the vanilla folder layout, with Anvil or Linear terrain region
/// files. The `path` setting of a world is its folder.
pub struct AnvilStorage {
    codec: ChunkCodec,
    upgrade: Option<Upgrade>,
    format: RegionFormat,
    worlds: Mutex<BTreeMap<String, Arc<Open>>>,
    /// One session lock for each folder: the dimensions of one save share it
    /// ([ADR-0107](../../../docs/adr/ADR-0107-worlds-share-a-vanilla-save-folder.md)).
    locks: Mutex<BTreeMap<PathBuf, Weak<SessionLock>>>,
    /// The folders outside a world that its linked folders may lead into.
    allowed_links: Vec<PathBuf>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic in another thread leaves the data as it was written: carry on.
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl AnvilStorage {
    /// A storage that converts chunks with `codec`.
    #[must_use]
    pub fn new(codec: ChunkCodec) -> Self {
        Self {
            codec,
            upgrade: None,
            format: RegionFile::FORMAT,
            worlds: Mutex::new(BTreeMap::new()),
            locks: Mutex::new(BTreeMap::new()),
            allowed_links: Vec::new(),
        }
    }

    fn world(&self, id: &str) -> Result<Arc<Open>, String> {
        lock(&self.worlds)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` is not open"))
    }
}

impl OldChunks for AnvilStorage {
    fn may_hold_old_chunks(&self, world: &str) -> bool {
        self.world(world).is_ok_and(|open| !open.regions.is_empty())
    }

    fn old_chunk(&self, world: &str, pos: ChunkPos) -> Result<Option<OldChunk>, String> {
        let open = self.world(world)?;
        if !open.old_regions.may_hold(pos) {
            return Ok(None);
        }
        open.old_chunk(self.upgrade.as_ref(), pos)
            .map_err(|e| e.to_string())
    }

    fn keep_blending_heights(&self, world: &str, pos: ChunkPos, heights: &[f32]) {
        if let Ok(open) = self.world(world) {
            lock(&open.blending).keep_heights(pos, heights);
        }
    }
}

impl WorldStorage for AnvilStorage {
    fn open(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        self.insert(world, settings, dimension, false)
    }

    fn open_read_only(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        self.insert(world, settings, dimension, true)
    }

    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let open = self.world(world)?;
        let mut out = Vec::with_capacity(chunks.len());
        let source = open.source(self.upgrade.as_ref());
        for pos in chunks {
            out.push(source.load(*pos).map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    // ponytail: every world with stored chunks may hold old ones, since a chunk that vanilla
    // upgraded and saved looks current in all but its `blending_data`. Upgrade path: record
    // at the first open whether any stored chunk has it.
    fn chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        let open = self.world(world)?;
        let found = open.regions.chunks().map_err(|e| e.to_string())?;
        Ok(found.into_iter().map(|(x, z)| ChunkPos { x, z }).collect())
    }

    fn points_of_interest(
        &self,
        world: &str,
        chunks: &[ChunkPos],
    ) -> Option<Result<Vec<Point>, String>> {
        let found = self.world(world).and_then(|open| {
            let version = open.codec.data_version;
            let mut found = Vec::new();
            for pos in chunks {
                let points = open.sidecars.points(*pos, version);
                found.extend(points.map_err(|e| e.to_string())?);
            }
            Ok(found)
        });
        Some(found)
    }

    fn usable_space(&self, world: &str) -> Option<u64> {
        let open = self.world(world).ok()?;
        orewyn_storage::file::usable(open.folder.root())
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        writable(open.lock.as_ref(), world)?;
        let held = Held::default();
        open.save(self.format, chunks.iter().map(|c| (c, &held)).collect())
    }

    fn save_shared(&self, world: &str, chunks: &[Saving]) -> Result<(), String> {
        let open = self.world(world)?;
        writable(open.lock.as_ref(), world)?;
        let chunks = chunks.iter().map(|s| (&*s.chunk, &s.held)).collect();
        open.save(self.format, chunks)
    }

    fn world_ready(
        &self,
        world: &str,
        seed: i64,
        spawn: Option<(i32, i32, i32)>,
        preset: &Preset,
    ) -> Result<(), String> {
        let open = self.world(world)?;
        writable(open.lock.as_ref(), world)?;
        let _level = lock(&open.level);
        let info = open.folder.read_level_info().map_err(|e| e.to_string())?;
        // A world that already has a seed is not changed, also when it came from vanilla.
        if info.seed.is_some() {
            return Ok(());
        }
        let name = open
            .folder
            .root()
            .file_name()
            .map_or_else(|| world.to_owned(), |n| n.to_string_lossy().into_owned());
        open.folder
            .write_level_info(
                &name,
                seed,
                // ponytail: a save with no overworld gets the default spawn. Upgrade path:
                // write the spawn point when an overworld world first opens the save.
                spawn.filter(|_| open.overworld).unwrap_or((0, 64, 0)),
                self.codec.data_version,
                preset,
            )
            .map_err(|e| e.to_string())
    }

    fn preset(&self, world: &str) -> Result<Option<Preset>, String> {
        let open = self.world(world)?;
        open.folder.read_preset().map_err(|e| e.to_string())
    }

    fn rewrites_regions(&self) -> bool {
        self.format.rewrites_whole
    }

    fn close(&self, world: &str) -> Result<(), String> {
        lock(&self.worlds).remove(world);
        Ok(())
    }
}
