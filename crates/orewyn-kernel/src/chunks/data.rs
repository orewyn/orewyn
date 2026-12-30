//! Applying the values that plugins store on the loaded chunks.

use std::sync::Arc;

use orewyn_shared::world::Chunk;
use orewyn_shared::world::plugin_data::{self, MAX_CHUNK};

use super::world::WorldChunks;
use crate::kernel::tick::State;
use crate::kernel::worlds::DataWrite;

impl WorldChunks {
    /// Stores one value on a full chunk or block, so the chunk is saved again. Returns
    /// whether it changed. The writes of a tick apply by plugin and not as they were asked,
    /// so what the plugin may do is checked again: the owner of a key may have removed or
    /// unshared it since. Nothing happens either when the chunk has gone.
    pub(crate) fn set_data(&mut self, write: &DataWrite) -> bool {
        let Some(entry) = self.entries.get_mut(&write.owner.chunk) else {
            return false;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return false;
        };
        let block = write.owner.block;
        let now = chunk.data.get(&block).map_or(&[][..], Vec::as_slice);
        let next = plugin_data::checked(now, &write.plugin, &write.key, &write.entry)
            .and_then(|value| plugin_data::with(now, &write.key, value));
        let Ok(next) = next else {
            return false;
        };
        let total: usize = chunk.data.values().map(Vec::len).sum();
        if next == now || total - now.len() + next.len() > MAX_CHUNK {
            return false;
        }
        let chunk: &mut Chunk = Arc::make_mut(chunk);
        if next.is_empty() {
            chunk.data.make_mut().remove(&block);
        } else {
            chunk.data.make_mut().insert(block, next);
        }
        entry.version += 1;
        entry.written = true;
        true
    }
}

impl State {
    /// [`Op::Data`](crate::kernel::worlds::Op::Data).
    pub(crate) fn write_data(&mut self, write: DataWrite) {
        let chunks = self.chunks.get_mut(&write.world);
        if chunks.is_some_and(|c| c.set_data(&write)) {
            // Published once the writes of the tick are done, as a block entity is.
            let at = (write.world, write.owner.chunk);
            self.blocks.stored.insert(at);
        }
    }
}
