//! The upgrade of old world data, between the storages and `vanilla:upgrade`
//! ([ADR-0480](../../../../docs/adr/ADR-0480-lighting-and-upgrade-traits-live-in-the-instance.md)).

/// Turns data of an older `DataVersion` into the current format.
pub trait WorldUpgrader: Send + Sync {
    /// Upgrades one compound that `data_version` wrote. `nbt` and the result are network NBT
    /// (a compound with no root name); `kind` is one of the `UPGRADE_*` constants.
    ///
    /// # Errors
    ///
    /// Returns a message if the data is older than the provider reads, or a step fails.
    fn upgrade(&self, kind: &str, data_version: i32, nbt: &[u8]) -> Result<Vec<u8>, String>;
}

/// The kind of data that [`WorldUpgrader::upgrade`] takes: a chunk.
pub const UPGRADE_CHUNK: &str = "chunk";
/// The root compound of `level.dat`.
pub const UPGRADE_LEVEL: &str = "level.dat";
/// One block entity.
pub const UPGRADE_BLOCK_ENTITY: &str = "block-entity";
/// One chunk of an entity file: `DataVersion`, `Position` and `Entities`.
pub const UPGRADE_ENTITIES: &str = "entities";

/// The oldest `DataVersion` that is upgraded: 1.18.
pub const UPGRADE_OLDEST: i32 = 2860;
