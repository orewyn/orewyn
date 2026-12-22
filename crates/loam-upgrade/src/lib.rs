//! `vanilla:upgrade`: brings Java Edition world data from 1.18 to the current `DataVersion`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use loam_world::provider::WorldUpgrader;

/// The oldest `DataVersion` that is upgraded: 1.18.
pub const OLDEST: i32 = 2860;

/// 26.4 and 26.4.1. The hotfix changed no block, biome or block entity data (the 37840 block
/// states have the same IDs, names and properties), so data between them needs no fixer.
const SAME_DATA: std::ops::RangeInclusive<i32> = 5136..=5141;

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
    fn upgrade(&self, _kind: &str, data_version: i32, nbt: &[u8]) -> Result<Vec<u8>, String> {
        if SAME_DATA.contains(&data_version) && SAME_DATA.contains(&self.target) {
            return Ok(nbt.to_vec());
        }
        Err(format!(
            "no fixers yet from {data_version} to {}",
            self.target
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_of_26_4_passes_to_26_4_1_and_older_data_has_no_fixer() {
        let upgrade = VanillaUpgrade::new(5141);
        assert_eq!(upgrade.upgrade("chunk", 5136, b"x"), Ok(b"x".to_vec()));
        assert!(upgrade.upgrade("chunk", 4000, b"x").is_err());
    }
}
