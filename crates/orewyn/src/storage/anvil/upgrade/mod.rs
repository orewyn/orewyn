//! Opening worlds of an older `DataVersion`: the layout move, `level.dat`, the backup and
//! the chunk upgrade. The fixers are behind the trait `WorldUpgrader`; this module
//! only says where the data is.

mod backup;
mod layout;
mod level;
mod load;
mod whole;
mod zoom;

use std::sync::Arc;

use crate::model::world_upgrade::WorldUpgrader;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

use crate::storage::anvil::error::AnvilError;

pub use backup::Backup;
pub(crate) use level::upgrade_world;
pub(crate) use load::Source;
pub use whole::{RegionJob, RegionReport};

/// The upgrade provider of a storage, and what to do with the backup.
#[derive(Clone)]
pub struct Upgrade {
    provider: Arc<dyn WorldUpgrader>,
    keep_backup: bool,
}

impl Upgrade {
    /// Upgrades with `provider`. With `keep_backup` false, a full upgrade removes the backup.
    #[must_use]
    pub fn new(provider: Arc<dyn WorldUpgrader>, keep_backup: bool) -> Self {
        Self {
            provider,
            keep_backup,
        }
    }

    pub(crate) const fn keeps_backup(&self) -> bool {
        self.keep_backup
    }

    /// Upgrades one compound that `from` wrote.
    pub(crate) fn apply(
        &self,
        what: &str,
        kind: &str,
        from: i32,
        nbt: &NbtCompound,
    ) -> Result<NbtCompound, AnvilError> {
        let fail = |reason: String| AnvilError::Invalid(format!("upgrading {what}: {reason}"));
        let out = self
            .provider
            .upgrade(kind, from, &encode_to_vec(nbt))
            .map_err(fail)?;
        NbtCompound::decode_stored(&mut out.as_slice()).map_err(|e| fail(e.to_string()))
    }
}

/// The `DataVersion` of a chunk, or of the `Data` of a `level.dat`.
pub(crate) fn data_version(nbt: &NbtCompound) -> Option<i32> {
    match nbt.get("DataVersion") {
        Some(Nbt::Int(v)) => Some(*v),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
