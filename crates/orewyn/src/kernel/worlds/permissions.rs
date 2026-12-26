//! What commands and the day cycle keep in the directory.

use std::collections::BTreeMap;

use crate::plugin::contracts::Handle;

use super::{Worlds, lock_err};

impl Worlds {
    /// Publishes the level of each named permission.
    pub(crate) fn set_permissions(&self, levels: BTreeMap<String, u8>) {
        if let Ok(mut p) = self.permissions.write() {
            *p = levels;
        }
    }

    /// Whether a player has a named permission: its operator level reaches
    /// the level of the permission.
    ///
    /// # Errors
    ///
    /// A stale handle, or a name that no plugin declares.
    pub fn has_permission(&self, player: Handle, name: &str) -> Result<bool, String> {
        let needed = self
            .permissions
            .read()
            .map_err(|_| lock_err())?
            .get(name)
            .copied()
            .ok_or_else(|| format!("no plugin declares the permission `{name}`"))?;
        Ok(self.client(player)?.operator >= needed)
    }

    /// Moves the spawn point of a world.
    pub(crate) fn set_spawn(&self, id: &str, spawn: (f64, f64, f64)) {
        if let Ok(mut d) = self.dir.write()
            && let Some(w) = d.worlds.get_mut(id)
        {
            w.spawn = spawn;
        }
    }

    /// Publishes the time of day of a world.
    pub(crate) fn set_day_time(&self, id: &str, day: u64) {
        // Only a change unshares the table: a view then stays the newest.
        if let Ok(mut all) = self.clocks.write()
            && all.get(id).is_none_or(|c| c.day != day)
        {
            all.entry(id.to_owned()).or_default().day = day;
        }
    }

    /// The time of day of a world, counted over all days.
    #[must_use]
    pub fn day_time(&self, id: &str) -> u64 {
        self.clocks
            .read()
            .ok()
            .and_then(|all| all.get(id).map(|c| c.day))
            .unwrap_or(0)
    }

    /// The ticks that a world has run.
    #[must_use]
    pub fn game_time(&self, id: &str) -> u64 {
        self.clocks
            .read()
            .ok()
            .and_then(|all| all.get(id).map(|c| c.game))
            .unwrap_or(0)
    }
}
