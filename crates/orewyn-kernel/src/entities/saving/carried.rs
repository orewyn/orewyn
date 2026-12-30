//! The block that an enderman carries. Its NBT names it, which an update does not change,
//! while the state ID that clients see is numbered anew.

use crate::kernel::entities::Entity;
use crate::kernel::tick::State;
use crate::model::{Metadata, MetadataValue};

/// Where the data of an enderman holds what it carries.
const CARRIED: u8 = 16;

impl State {
    /// Writes what `e` of the type `kind` carries into `nbt`, which is saved with it.
    pub(super) fn write_carried(&self, kind: &str, e: &Entity, nbt: &mut Vec<u8>) {
        let shown = e.metadata.iter().find_map(|entry| match entry {
            (CARRIED, MetadataValue::OptionalBlockState(state)) => u32::try_from(*state).ok(),
            _ => None,
        });
        let format = &self.player_settings.items.format;
        let blocks = self.worlds.block_registry();
        if let ("enderman", Some(state), Some(format), Some(blocks)) = (kind, shown, format, blocks)
        {
            *nbt = format.with_carried_block(&blocks, nbt, state);
        }
    }

    /// What clients are to see of what the network NBT `nbt` of an entity of the type `kind`
    /// says it carries. `None` if it names no block.
    pub(crate) fn carried_of(&self, kind: &str, nbt: &[u8]) -> Option<Metadata> {
        if kind != "enderman" {
            return None;
        }
        let format = self.player_settings.items.format.as_ref()?;
        let state = format.carried_block(&*self.worlds.block_registry()?, nbt)?;
        let state = i32::try_from(state).ok()?;
        Some((CARRIED, MetadataValue::OptionalBlockState(state)))
    }
}
