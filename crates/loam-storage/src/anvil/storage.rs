//! `vanilla:anvil`: the storage provider for the world storage contract.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use loam_world::codec::WorldMeta;
use loam_world::provider::WorldStorage;
use loam_world::{Chunk, ChunkPos, DimensionType};

use crate::anvil::compression::Compression;
use crate::anvil::convert::ChunkCodec;
use crate::anvil::error::AnvilError;
use crate::anvil::lock::SessionLock;
use crate::anvil::region::ChunkData;
use crate::anvil::sidecar::Sidecars;
use crate::anvil::upgrade::{Source, Upgrade};
use crate::anvil::world::{Regions, WorldFolder};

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
    _lock: Arc<SessionLock>,
}

/// Reads and writes worlds in the vanilla folder layout. The `path` setting of a world is its folder.
pub struct AnvilStorage {
    codec: ChunkCodec,
    upgrade: Option<Upgrade>,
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
            worlds: Mutex::new(BTreeMap::new()),
            locks: Mutex::new(BTreeMap::new()),
        }
    }

    /// Upgrades worlds and chunks of an older `DataVersion` instead of refusing them.
    #[must_use]
    pub fn with_upgrade(mut self, upgrade: Upgrade) -> Self {
        self.upgrade = Some(upgrade);
        self
    }

    fn world(&self, id: &str) -> Result<Arc<Mutex<Open>>, String> {
        lock(&self.worlds)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` is not open"))
    }

    fn session(&self, folder: &WorldFolder) -> Result<Arc<SessionLock>, AnvilError> {
        let root =
            std::fs::canonicalize(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
        let mut locks = lock(&self.locks);
        if let Some(held) = locks.get(&root).and_then(Weak::upgrade) {
            return Ok(held);
        }
        let new = Arc::new(SessionLock::acquire(&folder.session_lock())?);
        locks.insert(root, Arc::downgrade(&new));
        Ok(new)
    }

    fn open_world(
        &self,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<(Open, WorldMeta), AnvilError> {
        if settings.is_empty() {
            return Err(AnvilError::Invalid(
                "the world has no `path` setting".into(),
            ));
        }
        let folder = WorldFolder::new(settings);
        std::fs::create_dir_all(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
        let session = self.session(&folder)?;
        let info = self.current_level(&folder)?;
        let regions = folder.dimension(&dimension.id, true)?;
        let sidecars = Sidecars::open(&folder, &dimension.id)?;
        let overworld = dimension.id == DimensionType::OVERWORLD;
        let meta = WorldMeta {
            seed: info.seed,
            spawn: info.spawn.filter(|_| overworld),
        };
        let mut codec = self.codec.clone();
        codec.dimension = dimension.extent;
        Ok((
            Open {
                folder,
                regions,
                sidecars,
                codec,
                overworld,
                seed: info.seed,
                _lock: session,
            },
            meta,
        ))
    }
}

impl WorldStorage for AnvilStorage {
    fn open(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        let (open, meta) = self
            .open_world(settings, dimension)
            .map_err(|e| e.to_string())?;
        lock(&self.worlds).insert(world.to_owned(), Arc::new(Mutex::new(open)));
        Ok(meta)
    }

    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        let mut out = Vec::with_capacity(chunks.len());
        let Open {
            folder,
            regions,
            sidecars,
            codec,
            seed,
            ..
        } = &mut *open;
        let mut source = Source {
            codec,
            upgrade: self.upgrade.as_ref(),
            folder,
            regions,
            sidecars,
            seed: *seed,
        };
        for pos in chunks {
            out.push(source.load(*pos).map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    fn chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        let found = open.regions.chunks().map_err(|e| e.to_string())?;
        Ok(found.into_iter().map(|(x, z)| ChunkPos { x, z }).collect())
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX));
        // Sorted by region, so that a batch shares its region file and its syncs.
        let mut chunks: Vec<&Chunk> = chunks.iter().collect();
        chunks.sort_by_key(|c| (c.pos.x >> 5, c.pos.z >> 5));
        for batch in chunks.chunks(SAVE_BATCH) {
            let mut encoded = Vec::with_capacity(batch.len());
            for chunk in batch {
                let mut nbt = open.codec.encode(chunk).map_err(|e| e.to_string())?;
                let version = open.codec.data_version;
                open.sidecars
                    .split(chunk.pos, version, &mut nbt, now)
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
    ) -> Result<(), String> {
        let open = self.world(world)?;
        let open = lock(&open);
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
            )
            .map_err(|e| e.to_string())
    }

    fn close(&self, world: &str) -> Result<(), String> {
        lock(&self.worlds).remove(world);
        Ok(())
    }
}
