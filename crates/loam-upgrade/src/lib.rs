//! `vanilla:upgrade`: brings Java Edition world data from 1.18 to the current `DataVersion`.
//!
//! The data is upgraded one [`fixer::Fixer`] at a time, in `DataVersion` order, as the
//! vanilla server does. Unknown keys pass through unchanged.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod block_entities;
pub mod fixer;
mod fixers;
mod nbt;
mod nbt_values;
mod run;
mod walk;

use loam_protocol::{Decode, Nbt, NbtCompound, encode_to_vec};
use loam_world::provider::{UPGRADE_CHUNK, UPGRADE_LEVEL, WorldUpgrader};

pub use fixer::FixError;

/// The oldest `DataVersion` that is upgraded: 1.18.
pub const OLDEST: i32 = 2860;

/// 26.4 and 26.4.1. The hotfix changed no block, biome or block entity data (the 37840 block
/// states have the same IDs, names and properties), so data between them needs no fixer.
const SAME_DATA: std::ops::RangeInclusive<i32> = 5136..=5141;

/// Why an upgrade failed.
#[derive(Debug, thiserror::Error)]
pub enum UpgradeError {
    /// The data was written before 1.18.
    #[error(
        "DataVersion {found} is older than 1.18 (DataVersion {OLDEST}), the oldest that Loam \
         upgrades: run the vanilla server with --forceUpgrade first"
    )]
    TooOld {
        /// The `DataVersion` of the data.
        found: i32,
    },
    /// The kind is not one of the `UPGRADE_*` constants.
    #[error("there is no data of kind `{0}`")]
    Kind(String),
    /// A step failed.
    #[error("the step to DataVersion {version} ({name}) failed at {source}")]
    Step {
        /// The `DataVersion` of the step.
        version: i32,
        /// The name of the step.
        name: &'static str,
        /// The key and the reason.
        source: FixError,
    },
    /// The input or output is not NBT.
    #[error("the data is not NBT: {0}")]
    Nbt(String),
}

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

    /// Upgrades `data`, which `from` wrote, in place, and sets its `DataVersion`.
    ///
    /// # Errors
    ///
    /// Fails if `from` is older than 1.18, `kind` is unknown or a step fails.
    pub fn upgrade_nbt(
        &self,
        kind: &str,
        from: i32,
        data: &mut NbtCompound,
    ) -> Result<(), UpgradeError> {
        run::run(fixers::FIXERS, kind, from, self.target, data)?;
        let version = Nbt::Int(self.target);
        if kind == UPGRADE_CHUNK {
            data.insert("DataVersion", version);
        } else if kind == UPGRADE_LEVEL {
            nbt::child(data, "Data", |d| {
                d.insert("DataVersion", version);
                Ok(())
            })
            .map_err(|source| UpgradeError::Step {
                version: self.target,
                name: "set the DataVersion",
                source,
            })?;
        }
        Ok(())
    }
}

impl WorldUpgrader for VanillaUpgrade {
    fn upgrade(&self, kind: &str, data_version: i32, nbt: &[u8]) -> Result<Vec<u8>, String> {
        if SAME_DATA.contains(&data_version) && SAME_DATA.contains(&self.target) {
            return Ok(nbt.to_vec());
        }
        let mut input = nbt;
        let mut data = NbtCompound::decode(&mut input)
            .map_err(|e| UpgradeError::Nbt(e.to_string()).to_string())?;
        self.upgrade_nbt(kind, data_version, &mut data)
            .map_err(|e| e.to_string())?;
        Ok(encode_to_vec(&data))
    }
}

#[cfg(test)]
mod tests;
