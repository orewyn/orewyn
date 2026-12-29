//! What an open world keeps outside its chunks: the seed and the spawn point.

use orewyn_shared::world::Preset;

use super::{Open, lock};
use crate::read_only::writable;

impl Open {
    /// Gives a world with no seed its `level.dat`.
    pub(super) fn ready(
        &self,
        world: &str,
        seed: i64,
        spawn: Option<(i32, i32, i32)>,
        preset: &Preset,
        data_version: i32,
    ) -> Result<(), String> {
        writable(self.lock.as_ref(), world)?;
        let _level = lock(&self.level);
        let info = self.folder.read_level_info().map_err(|e| e.to_string())?;
        // A world that already has a seed is not changed, also when it came from vanilla.
        if info.seed.is_some() {
            return Ok(());
        }
        let name = self
            .folder
            .root()
            .file_name()
            .map_or_else(|| world.to_owned(), |n| n.to_string_lossy().into_owned());
        self.folder
            .write_level_info(
                &name,
                seed,
                // ponytail: a save with no overworld gets the default spawn. Upgrade path:
                // write the spawn point when an overworld world first opens the save.
                spawn.filter(|_| self.overworld).unwrap_or((0, 64, 0)),
                data_version,
                preset,
            )
            .map_err(|e| e.to_string())
    }

    /// Writes a spawn point that was set while the world runs.
    pub(super) fn keep_spawn(
        &self,
        world: &str,
        spawn: (i32, i32, i32),
        rotation: [f32; 2],
        data_version: i32,
    ) -> Result<(), String> {
        writable(self.lock.as_ref(), world)?;
        let _level = lock(&self.level);
        self.folder
            .write_spawn(&self.dimension, spawn, rotation, data_version)
            .map_err(|e| e.to_string())
    }
}
