//! What commands and the day cycle keep in the directory.

mod declared;
mod entries;
pub(crate) mod operator;

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};
use crate::model::ManagementCall;
use crate::model::access::Access;
use uuid::Uuid;

pub use declared::Declared;
pub use entries::{PermissionEntries, PlayerPermissions};

/// What `host:access` reads.
#[derive(Debug, Clone)]
pub struct Lists {
    /// The lists that the logins and the commands use.
    pub access: Arc<Access>,
    /// In offline mode, the ID of a player by name.
    pub offline_id: Option<fn(&str) -> Uuid>,
}

impl Worlds {
    /// Publishes the named permissions.
    pub(crate) fn set_permissions(&self, declared: BTreeMap<String, Declared>) {
        self.permissions.set(declared);
    }

    /// Publishes the access lists for `host:access`.
    pub(crate) fn set_access(&self, lists: Lists) {
        self.access.set(Some(lists));
    }

    /// The operators, the bans and the whitelist.
    ///
    /// # Errors
    ///
    /// Before the instance published them.
    pub fn access(&self) -> Result<Lists, String> {
        (*self.access.share()).clone().ok_or_else(lock_err)
    }

    /// Queues a change of the access lists for the end of the calls of this tick.
    ///
    /// # Errors
    ///
    /// When the queue cannot be reached.
    pub fn change_access(&self, by: &Sender<'_>, change: ManagementCall) -> Result<(), String> {
        self.push(by, Op::Access(Box::new(change)))
    }

    /// Whether a player has a named permission: what plugins allow and deny to it says so, or
    /// else its operator level, which reaches the level of the permission or not.
    ///
    /// # Errors
    ///
    /// A stale handle, or a name that no plugin declares.
    pub fn has_permission(&self, player: Handle, name: &str) -> Result<bool, String> {
        let needed = self.published_level(name)?;
        let needed = needed.ok_or_else(|| format!("no plugin declares the permission `{name}`"))?;
        self.reaches(player, name, needed)
    }

    /// Whether a player has a right of operators.
    pub(crate) fn may(&self, player: Handle, right: operator::Right) -> Result<bool, String> {
        // Before the levels are published, the default counts.
        let needed = self.published_level(right.name)?.unwrap_or(right.level);
        self.reaches(player, right.name, needed)
    }

    fn published_level(&self, name: &str) -> Result<Option<u8>, String> {
        self.published(|declared| declared.get(name).map(|p| p.level))
    }

    /// Reads the published named permissions.
    fn published<T>(
        &self,
        read: impl FnOnce(&BTreeMap<String, Declared>) -> T,
    ) -> Result<T, String> {
        let declared = self.permissions.read().map_err(|_| lock_err())?;
        Ok(read(&declared))
    }

    fn reaches(&self, player: Handle, name: &str, needed: u8) -> Result<bool, String> {
        self.with_client(player, |row| {
            let said = row.permissions.value(name);
            said.unwrap_or(row.operator >= needed)
        })
    }

    /// Moves the spawn point of a world.
    pub fn set_spawn(&self, id: &str, spawn: (f64, f64, f64), rotation: [f32; 2]) {
        if let Ok(mut d) = self.dir.write()
            && let Some(w) = d.worlds.get_mut(id)
        {
            w.spawn = spawn;
            w.rotation = rotation;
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
