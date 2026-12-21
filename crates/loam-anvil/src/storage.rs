//! `vanilla:anvil`: the storage provider for the world storage contract.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use loam_protocol::NbtCompound;
use loam_world::codec::WorldMeta;
use loam_world::provider::WorldStorage;
use loam_world::{Chunk, ChunkPos};

use crate::compression::Compression;
use crate::convert::ChunkCodec;
use crate::error::AnvilError;
use crate::lock::SessionLock;
use crate::world::{Regions, WorldFolder};

const OVERWORLD: &str = "minecraft:overworld";

struct Open {
    folder: WorldFolder,
    regions: Regions,
    /// `None` for a world opened read-only, which also refuses writes.
    lock: Option<SessionLock>,
}

/// Reads and writes worlds in the vanilla folder layout. The `path` setting of a world is its folder.
pub struct AnvilStorage {
    codec: ChunkCodec,
    worlds: Mutex<BTreeMap<String, Arc<Mutex<Open>>>>,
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
            worlds: Mutex::new(BTreeMap::new()),
        }
    }

    fn world(&self, id: &str) -> Result<Arc<Mutex<Open>>, String> {
        lock(&self.worlds)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` is not open"))
    }

    fn open_world(&self, settings: &str, read_only: bool) -> Result<(Open, WorldMeta), AnvilError> {
        if settings.is_empty() {
            return Err(AnvilError::Invalid(
                "the world has no `path` setting".into(),
            ));
        }
        let folder = WorldFolder::new(settings);
        let lock = if read_only {
            check_exists(&folder)?;
            None
        } else {
            std::fs::create_dir_all(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
            Some(SessionLock::acquire(&folder.session_lock())?)
        };
        let info = folder.read_level_info()?;
        if let Some(found) = info.data_version
            && found != self.codec.data_version
        {
            return Err(AnvilError::Invalid(format!(
                "{} has DataVersion {found}, but this version of Loam reads {}: \
                 upgrading older worlds arrives in milestone 0.1.4",
                folder.level_dat().display(),
                self.codec.data_version
            )));
        }
        let regions = if read_only {
            folder.dimension_read_only(OVERWORLD)?
        } else {
            folder.dimension(OVERWORLD, true)?
        };
        let meta = WorldMeta {
            seed: info.seed,
            spawn: info.spawn,
        };
        Ok((
            Open {
                folder,
                regions,
                lock,
            },
            meta,
        ))
    }

    fn insert(&self, world: &str, settings: &str, read_only: bool) -> Result<WorldMeta, String> {
        let (open, meta) = self
            .open_world(settings, read_only)
            .map_err(|e| e.to_string())?;
        lock(&self.worlds).insert(world.to_owned(), Arc::new(Mutex::new(open)));
        Ok(meta)
    }
}

/// A read-only world must be there already: a `level.dat` or overworld region files.
fn check_exists(folder: &WorldFolder) -> Result<(), AnvilError> {
    let region = folder.dimension_dir(OVERWORLD)?.join("region");
    if folder.level_dat().is_file() || region.is_dir() {
        return Ok(());
    }
    Err(AnvilError::Invalid(format!(
        "{} is not a world: it has no level.dat and no region folder",
        folder.root().display()
    )))
}

impl WorldStorage for AnvilStorage {
    fn open(&self, world: &str, settings: &str) -> Result<WorldMeta, String> {
        self.insert(world, settings, false)
    }

    fn open_read_only(&self, world: &str, settings: &str) -> Result<WorldMeta, String> {
        self.insert(world, settings, true)
    }

    fn stored_chunks(&self, world: &str) -> Result<Vec<ChunkPos>, String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        let chunks = open.regions.chunks().map_err(|e| e.to_string())?;
        Ok(chunks.into_iter().map(|(x, z)| ChunkPos { x, z }).collect())
    }

    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        let mut out = Vec::with_capacity(chunks.len());
        for pos in chunks {
            let nbt: Option<NbtCompound> = open
                .regions
                .read_nbt(pos.x, pos.z)
                .map_err(|e| e.to_string())?;
            out.push(
                nbt.map(|n| self.codec.decode(&n))
                    .transpose()
                    .map_err(|e| e.to_string())?,
            );
        }
        Ok(out)
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
        if open.lock.is_none() {
            return Err(format!("world `{world}` is open read-only"));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX));
        for chunk in chunks {
            let nbt = self.codec.encode(chunk).map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            nbt.encode_named("", &mut bytes);
            open.regions
                .write_chunk(chunk.pos.x, chunk.pos.z, &bytes, Compression::Zlib, now)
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
        if open.lock.is_none() {
            return Err(format!("world `{world}` is open read-only"));
        }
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
                spawn.unwrap_or((0, 64, 0)),
                self.codec.data_version,
            )
            .map_err(|e| e.to_string())
    }

    fn close(&self, world: &str) -> Result<(), String> {
        lock(&self.worlds).remove(world);
        Ok(())
    }
}
