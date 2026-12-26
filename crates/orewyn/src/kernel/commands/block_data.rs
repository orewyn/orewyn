//! The `{...}` data of the block arguments of `setblock` and `fill`
//! ([ADR-0250](../../../../docs/adr/ADR-0250-block-data-in-setblock-and-fill.md)).

use std::sync::Arc;

use crate::model::item::ContainerFormat;
use orewyn_shared::world::BlockRegistry;

use crate::kernel::tick::State;

/// The most bytes of block data that one `fill` writes: 1 KiB for each block of the
/// default `max_block_modifications`.
pub(super) const MAX_FILL_DATA: u64 = 32 << 20;

/// The data of one block argument, in the stored form.
pub(super) struct BlockData {
    format: Arc<dyn ContainerFormat>,
    bytes: Vec<u8>,
}

impl BlockData {
    /// Whether the block entity holds all that the data names: the test of a `fill` filter.
    pub(super) fn held_by(&self, block_entity: Option<&[u8]>) -> bool {
        block_entity.is_some_and(|e| self.format.holds_data(e, &self.bytes))
    }
}

impl State {
    /// Reads the data of a block argument, if it has any.
    pub(super) fn block_data(&self, text: Option<&str>) -> Result<Option<BlockData>, String> {
        let Some(text) = text else {
            return Ok(None);
        };
        let format = self.inventories.data.format.clone();
        let format = format.ok_or("This instance keeps no block entities")?;
        let bytes = format.data_from_text(text)?;
        Ok(Some(BlockData { format, bytes }))
    }

    /// The block entity that a block with this data gets. A block without a block entity
    /// takes no data, as in vanilla.
    pub(super) fn entity_with(
        &self,
        registry: &BlockRegistry,
        state: u32,
        data: Option<&BlockData>,
    ) -> Option<Vec<u8>> {
        let data = data?;
        let block = registry.block_name(state)?;
        let kind = self.commands.block_entities.get(block)?;
        Some(data.format.with_data(kind, &data.bytes))
    }
}
