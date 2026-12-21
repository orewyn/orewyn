//! `vanilla:upgrade`: brings Java Edition world data from 1.18 to the current `DataVersion`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use loam_world::provider::WorldUpgrader;

/// The oldest `DataVersion` that is upgraded: 1.18.
pub const OLDEST: i32 = 2860;

/// The first-party provider of `loam:world-upgrade/api`.
#[derive(Debug, Clone, Copy)]
pub struct VanillaUpgrade {
    target: i32,
}

impl VanillaUpgrade {
    /// An upgrader whose output has `DataVersion` `target`.
    #[must_use]
    pub const fn new(target: i32) -> Self {
        Self { target }
    }
}

impl WorldUpgrader for VanillaUpgrade {
    fn upgrade(&self, _kind: &str, data_version: i32, _nbt: &[u8]) -> Result<Vec<u8>, String> {
        Err(format!(
            "no fixers yet from {data_version} to {}",
            self.target
        ))
    }
}
