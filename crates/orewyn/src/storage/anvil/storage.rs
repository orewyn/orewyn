//! `vanilla:anvil`: the storage provider for the world storage contract.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use orewyn_shared::world::codec::WorldMeta;
use orewyn_shared::world::poi::{Point, points_in};
use orewyn_shared::world::provider::{OldChunk, WorldStorage};
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset};

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::container::RegionFormat;
use crate::storage::anvil::convert::ChunkCodec;
use crate::storage::anvil::lock::SessionLock;
use crate::storage::anvil::read_only::writable;
use crate::storage::anvil::region::ChunkData;
use crate::storage::anvil::sidecar::Sidecars;
use crate::storage::anvil::upgrade::Upgrade;
use crate::storage::anvil::world::{Regions, WorldFolder};

mod old;
mod opening;
mod upgrading;

/// The chunks that are encoded before they are written, so a large save does not hold them all.
const SAVE_BATCH: usize = 64;

struct Open {
    folder: WorldFolder,
    regions: Regions,
    sidecars: Sidecars,
    /// The codec with the height of this world's dimension.
    codec: ChunkCodec,
    /// Whether this is the overworld, which owns the spawn point of `level.dat`.
    overworld: bool,
    seed: Option<i64>,
    /// `None` for a world opened read-only, which also refuses writes.
    lock: Option<Arc<SessionLock>>,
}

/// Reads and writes worlds in the vanilla folder layout, with Anvil or Linear terrain region
/// files. The `path` setting of a world is its folder.
pub struct AnvilStorage {
    codec: ChunkCodec,
    upgrade: Option<Upgrade>,
    format: RegionFormat,
    worlds: Mutex<BTreeMap<String, Arc<Mutex<Open>>>>,
    /// One session lock for each folder: the dimensions of one save share it
    /// ([ADR 0136](../../../docs/adr/0136-worlds-share-a-vanilla-save-folder.md)).
    locks: Mutex<BTreeMap<PathBuf, Weak<SessionLock>>>,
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
            format: RegionFormat::Anvil,
            worlds: Mutex::new(BTreeMap::new()),
            locks: Mutex::new(BTreeMap::new()),
        }
    }

    fn world(&self, id: &str) -> Result<Arc<Mutex<Open>>, String> {
        lock(&self.worlds)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` is not open"))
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
        let mut open = lock(&open);
        let mut out = Vec::with_capacity(chunks.len());
        let mut source = open.source(self.upgrade.as_ref());
        for pos in chunks {
            out.push(source.load(*pos).map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    // ponytail: every world with stored chunks may hold old ones, since a chunk that vanilla
    // upgraded and saved looks current in all but its `blending_data`. Upgrade path: record
    // at the first open whether any stored chunk has it.
    fn may_hold_old_chunks(&self, world: &str) -> bool {
        self.world(world)
            .is_ok_and(|open| !lock(&open).regions.is_empty())
    }

    fn old_chunk(&self, world: &str, pos: ChunkPos) -> Result<Option<OldChunk>, String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        open.old_chunk(self.upgrade.as_ref(), pos)
            .map_err(|e| e.to_string())
    }

    fn chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        let found = open.regions.chunks().map_err(|e| e.to_string())?;
        Ok(found.into_iter().map(|(x, z)| ChunkPos { x, z }).collect())
    }

    fn points_of_interest(
        &self,
        world: &str,
        chunks: &[ChunkPos],
    ) -> Option<Result<Vec<Point>, String>> {
        let found = self.world(world).and_then(|open| {
            let mut open = lock(&open);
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
        let open = lock(&open);
        crate::storage::file::usable(open.folder.root())
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        writable(open.lock.as_ref(), world)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX));
        // Sorted by region, so that a batch shares its region file and its syncs.
        let mut chunks: Vec<&Chunk> = chunks.iter().collect();
        chunks.sort_by_key(|c| (c.pos.x >> 5, c.pos.z >> 5));
        // Each region file is written once for each batch of its chunks, so a format that
        // writes the file whole takes all of them at once.
        let size = match self.format {
            RegionFormat::Anvil => SAVE_BATCH,
            RegionFormat::Linear => usize::MAX,
        };
        let regions =
            chunks.chunk_by(|a, b| (a.pos.x >> 5, a.pos.z >> 5) == (b.pos.x >> 5, b.pos.z >> 5));
        for batch in regions.flat_map(|region| region.chunks(size)) {
            let mut encoded = Vec::with_capacity(batch.len());
            for chunk in batch {
                let mut nbt = open.codec.encode(chunk).map_err(|e| e.to_string())?;
                let version = open.codec.data_version;
                let points = points_in(chunk, &open.codec.registries.blocks, |_| true);
                open.sidecars
                    .split(chunk.pos, version, &mut nbt, &points, now)
                    .map_err(|e| e.to_string())?;
                let mut bytes = Vec::new();
                nbt.encode_named("", &mut bytes);
                encoded.push((chunk.pos.x, chunk.pos.z, bytes));
            }
            let batch: Vec<ChunkData<'_>> = encoded
                .iter()
                .map(|(x, z, bytes)| (*x, *z, bytes.as_slice()))
                .collect();
            open.regions
                .write_chunks(&batch, Compression::Zlib, now)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn world_ready(
        &self,
        world: &str,
        seed: i64,
        spawn: Option<(i32, i32, i32)>,
        preset: &Preset,
    ) -> Result<(), String> {
        let open = self.world(world)?;
        let open = lock(&open);
        writable(open.lock.as_ref(), world)?;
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
        let open = lock(&open);
        open.folder.read_preset().map_err(|e| e.to_string())
    }

    fn rewrites_regions(&self) -> bool {
        self.format == RegionFormat::Linear
    }

    fn close(&self, world: &str) -> Result<(), String> {
        lock(&self.worlds).remove(world);
        Ok(())
    }
}
