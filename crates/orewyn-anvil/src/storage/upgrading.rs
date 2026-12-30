//! Upgrading a world that an older version saved.

use std::sync::Arc;

use super::AnvilStorage;
use crate::error::AnvilError;
use crate::level::LevelInfo;
use crate::lock::{SessionLock, shared_lock};
use crate::upgrade::{Backup, RegionJob, upgrade_world};
use crate::world::WorldFolder;

impl AnvilStorage {
    /// Prepares the world at `settings` and lists what a full upgrade of its chunks has
    /// to do: one job for each region file. The jobs can run in parallel.
    ///
    /// # Errors
    ///
    /// Fails if the world cannot be opened, or has no upgrade provider.
    pub fn upgrade_jobs(
        &self,
        settings: &str,
    ) -> Result<(Vec<RegionJob>, Arc<SessionLock>), AnvilError> {
        let Some(upgrade) = &self.upgrade else {
            return Err(AnvilError::Invalid("there is no upgrade provider".into()));
        };
        let folder = WorldFolder::new(settings);
        std::fs::create_dir_all(folder.root()).map_err(|e| AnvilError::io(folder.root(), e))?;
        let session = shared_lock(&mut super::lock(&self.locks), &folder, &self.allowed_links)?;
        self.current_level(&folder)?;
        let jobs = RegionJob::all(folder.root(), upgrade, self.codec.data_version, self.format)?
            .into_iter()
            .map(|job| {
                job.with_compression(self.compression)
                    .with_clock(Arc::clone(&self.clock))
            })
            .collect();
        Ok((jobs, session))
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

    /// The level info of a world. A world opened to be written is upgraded first if it is
    /// older; a read-only one is never changed, so an older version is refused.
    pub(super) fn level(
        &self,
        folder: &WorldFolder,
        read_only: bool,
    ) -> Result<LevelInfo, AnvilError> {
        if !read_only {
            return self.current_level(folder);
        }
        let info = folder.read_level_info()?;
        let current = self.codec.data_version;
        match info.data_version.filter(|v| *v != current) {
            None => Ok(info),
            Some(found) => Err(AnvilError::Invalid(format!(
                "{} has DataVersion {found}, but a read-only world must have {current}: \
                 load it once as a world to upgrade it",
                folder.level_dat().display(),
            ))),
        }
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
                "{} has DataVersion {found}, but this version of Orewyn reads {current}: \
                 upgrading older worlds arrives in milestone 0.1.4",
                folder.level_dat().display(),
            ))),
        }
    }
}
