//! What commands change in the directory: permission levels and spawn points.

use std::collections::BTreeMap;

use loam_contracts::Handle;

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
}
