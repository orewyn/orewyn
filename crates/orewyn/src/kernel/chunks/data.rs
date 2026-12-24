//! Applying the values that plugins store on the loaded chunks.

use std::sync::Arc;

use orewyn_shared::world::Chunk;
use orewyn_shared::world::plugin_data::{self, MAX_CHUNK};
use orewyn_shared::world::tag::Tag;

use super::world::WorldChunks;
use crate::kernel::tick::State;
use crate::kernel::worlds::{DataOwner, DataWrite};

impl WorldChunks {
    /// Sets or removes one key of a full chunk or block, so the chunk is saved again.
    /// Returns whether it changed: not when the chunk has gone, or a limit that two plugins
    /// pass together.
    pub(crate) fn set_data(&mut self, owner: DataOwner, key: &str, value: Option<Tag>) -> bool {
        let Some(entry) = self.entries.get_mut(&owner.chunk) else {
            return false;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return false;
        };
        let now = chunk.data.get(&owner.block).map_or(&[][..], Vec::as_slice);
        let Ok(next) = plugin_data::with(now, key, value) else {
            return false;
        };
        let total: usize = chunk.data.values().map(Vec::len).sum();
        if next == now || total - now.len() + next.len() > MAX_CHUNK {
            return false;
        }
        let chunk: &mut Chunk = Arc::make_mut(chunk);
        if next.is_empty() {
            chunk.data.remove(&owner.block);
        } else {
            chunk.data.insert(owner.block, next);
        }
        entry.version += 1;
        entry.written = true;
        true
    }
}

impl State {
    /// [`Op::Data`](crate::kernel::worlds::Op::Data).
    pub(crate) fn write_data(&mut self, write: DataWrite) {
        let DataWrite {
            world,
            owner,
            key,
            value,
        } = write;
        let chunks = self.chunks.get_mut(&world);
        if chunks.is_some_and(|c| c.set_data(owner, &key, value)) {
            // Published once the writes of the tick are done, as a block entity is.
            self.blocks.stored.insert((world, owner.chunk));
        }
    }
}
