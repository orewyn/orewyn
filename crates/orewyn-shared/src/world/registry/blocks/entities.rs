//! Which blocks have a block entity, and the protocol ID of each type. Both come from vanilla's
//! reports and are empty unless a server sets them.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use crate::world::prelude::*;
use crate::world::registry::BlockRegistry;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct BlockEntities {
    /// The protocol ID of each block entity type, by name.
    types: BTreeMap<String, i32>,
    /// The block entity type of each block that has one, by block name.
    of_blocks: BTreeMap<String, String>,
}

impl BlockRegistry {
    /// Sets the protocol ID of each block entity type, which a chunk packet names, and the block
    /// entity type of each block that has one.
    #[must_use]
    pub fn with_block_entities(
        mut self,
        types: BTreeMap<String, i32>,
        of_blocks: BTreeMap<String, String>,
    ) -> Self {
        self.entities = Arc::new(BlockEntities { types, of_blocks });
        self
    }

    /// The protocol ID of a block entity type, such as `minecraft:chest`.
    #[must_use]
    pub fn block_entity_type(&self, name: &str) -> Option<i32> {
        self.entities.types.get(name).copied()
    }

    /// The block entity type of a block, such as `minecraft:sign` for `minecraft:oak_sign`.
    #[must_use]
    pub fn block_entity_of(&self, block: &str) -> Option<&str> {
        self.entities.of_blocks.get(block).map(String::as_str)
    }
}
