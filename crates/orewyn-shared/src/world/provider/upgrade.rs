//! The typed form of the world upgrade contract.

use crate::world::prelude::*;

/// `orewyn:world-upgrade/api`: turns data of an older `DataVersion` into the current format.
pub trait WorldUpgrader: Send + Sync {
    /// Upgrades one compound that `data_version` wrote. `nbt` and the result are network NBT
    /// (a compound with no root name); `kind` is one of the `UPGRADE_*` constants.
    ///
    /// # Errors
    ///
    /// Returns a message if the data is older than the provider reads, or a step fails.
    fn upgrade(&self, kind: &str, data_version: i32, nbt: &[u8]) -> Result<Vec<u8>, String>;
}
