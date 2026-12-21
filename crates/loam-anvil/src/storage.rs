//! `vanilla:anvil`: the storage provider for the world storage contract.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use loam_world::codec::WorldMeta;
use loam_world::provider::WorldStorage;
use loam_world::{Chunk, ChunkPos};

use crate::compression::Compression;
use crate::convert::ChunkCodec;
use crate::error::AnvilError;
use crate::level::LevelInfo;
use crate::lock::SessionLock;
use crate::upgrade::{Backup, RegionJob, Source, Upgrade, upgrade_world};
use crate::world::{Regions, WorldFolder};

const OVERWORLD: &str = "minecraft:overworld";

struct Open {
    folder: WorldFolder,
    regions: Regions,
    seed: Option<i64>,
    lock: SessionLock,
}

/// Reads and writes worlds in the vanilla folder layout. The `path` setting of a world is its folder.
pub struct AnvilStorage {
    codec: ChunkCodec,
    upgrade: Option<Upgrade>,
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
            upgrade: None,
            worlds: Mutex::new(BTreeMap::new()),
        }
    }

    /// Upgrades worlds and chunks of an older `DataVersion` instead of refusing them.
    #[must_use]
    pub fn with_upgrade(mut self, upgrade: Upgrade) -> Self {
        self.upgrade = Some(upgrade);
        self
    }

    /// Prepares the world at `settings` and lists what a full upgrade of its chunks has
    /// to do: one job for each region file. The jobs can run in parallel.
    ///
    /// # Errors
    ///
    /// Fails if the world cannot be opened, or has no upgrade provider.
    pub fn upgrade_jobs(
        &self,
        settings: &str,
    ) -> Result<(Vec<RegionJob>, SessionLock), AnvilError> {
        let Some(upgrade) = &self.upgrade else {
            return Err(AnvilError::Invalid("there is no upgrade provider".into()));
        };
        let (open, _) = self.open_world(settings)?;
        let jobs = RegionJob::all(open.folder.root(), upgrade, self.codec.data_version)?;
        Ok((jobs, open.lock))
    }

    /// Ends a full upgrade of the world at `settings`: removes the backup unless the
    /// config keeps it.
    ///
    /// # Errors
    ///
    /// Fails if the backup cannot be removed.
    pub fn upgrade_done(&self, settings: &str) -> Result<(), AnvilError> {
        match &self.upgrade {
            Some(u) if !u.keeps_backup() => Backup::remove_all(std::path::Path::new(settings)),
            _ => Ok(()),
        }
    }

    fn world(&self, id: &str) -> Result<Arc<Mutex<Open>>, String> {
        lock(&self.worlds)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("world `{id}` is not open"))
    }

    /// The level info of the world, upgraded first if the world is older.
    fn current_level(&self, folder: &WorldFolder) -> Result<LevelInfo, AnvilError> {
        let info = folder.read_level_info()?;
        let current = self.codec.data_version;
        let Some(found) = info.data_version.filter(|v| *v != current) else {
            return Ok(info);
        };
        match &self.upgrade {
            Some(upgrade) if found < current => {
                upgrade_world(folder, upgrade, found, current)?;
                folder.read_level_info()
            }
            _ => Err(AnvilError::Invalid(format!(
                "{} has DataVersion {found}, but this version of Loam reads {current}: \
                 upgrading older worlds arrives in milestone 0.1.4",
                folder.level_dat().display(),
            ))),
        }
    }

    fn open_world(&self, settings: &str) -> Result<(Open, WorldMeta), AnvilError> {
        if settings.is_empty() {
            return Err(AnvilError::Invalid(
                "the world has no `path` setting".into(),
            ));
        }
        let folder = WorldFolder::new(settings);
        std::fs::create_dir_all(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
        let session = SessionLock::acquire(&folder.session_lock())?;
        let info = self.current_level(&folder)?;
        let regions = folder.dimension(OVERWORLD, true)?;
        let meta = WorldMeta {
            seed: info.seed,
            spawn: info.spawn,
        };
        Ok((
            Open {
                folder,
                regions,
                seed: info.seed,
                lock: session,
            },
            meta,
        ))
    }
}

impl WorldStorage for AnvilStorage {
    fn open(&self, world: &str, settings: &str) -> Result<WorldMeta, String> {
        let (open, meta) = self.open_world(settings).map_err(|e| e.to_string())?;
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
            seed,
            ..
        } = &mut *open;
        let mut source = Source {
            codec: &self.codec,
            upgrade: self.upgrade.as_ref(),
            folder,
            regions,
            seed: *seed,
        };
        for pos in chunks {
            out.push(source.load(*pos).map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    fn save(&self, world: &str, chunks: &[Chunk]) -> Result<(), String> {
        let open = self.world(world)?;
        let mut open = lock(&open);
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
