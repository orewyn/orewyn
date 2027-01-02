//! What the saved bytes of the block entities say, decoded once and kept until they change
//! (issue 1518). The bytes stay what is saved, sent and given to plugins.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{BlockPos, ChunkPos};

use super::world::WorldChunks;
use crate::model::item::{ContainerData, ItemData};

/// The decoded form of one container's block entity.
#[derive(Debug)]
pub(crate) struct Parsed {
    /// The bytes it was read from. Comparing them finds every write, whoever made it.
    nbt: Vec<u8>,
    items: Arc<ItemData>,
    pub data: ContainerData,
    /// Whether a loot table still has to fill it.
    pub loot: bool,
}

/// The containers of one chunk that were read, which leave memory with the chunk.
#[derive(Default)]
pub(super) struct ParsedContainers(Mutex<BTreeMap<BlockPos, Arc<Parsed>>>);

impl ParsedContainers {
    /// What `nbt` says, from `read` only if these bytes and `items` were not read before.
    fn get(
        &self,
        pos: BlockPos,
        nbt: &[u8],
        items: &Arc<ItemData>,
        read: impl FnOnce() -> (ContainerData, bool),
    ) -> Arc<Parsed> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let held = all
            .get(&pos)
            .filter(|p| p.nbt == nbt && Arc::ptr_eq(&p.items, items));
        if let Some(held) = held {
            return Arc::clone(held);
        }
        let (data, loot) = read();
        let parsed = Arc::new(Parsed {
            nbt: nbt.to_vec(),
            items: Arc::clone(items),
            data,
            loot,
        });
        all.insert(pos, Arc::clone(&parsed));
        parsed
    }

    pub(super) fn forget(&mut self, pos: BlockPos) {
        let all = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        all.remove(&pos);
    }
}

impl WorldChunks {
    /// The container that the block entity at `pos` of a full chunk holds. `None` without a
    /// block entity, or without a format to read it.
    pub(crate) fn parsed_container(
        &self,
        items: &Arc<ItemData>,
        pos @ [x, y, z]: Pos,
    ) -> Option<Arc<Parsed>> {
        let format = items.format.as_ref()?;
        let nbt = self.block_entity(pos)?;
        let entry = self.entries.get(&ChunkPos::of_block(x, z))?;
        let read = || (format.read(&items.table, nbt), format.has_loot(nbt));
        Some(entry.parsed.get(BlockPos { x, y, z }, nbt, items, read))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn unchanged_bytes_are_read_once() {
        let cache = ParsedContainers::default();
        let items = Arc::new(ItemData::default());
        let reads = Cell::new(0);
        let get = |nbt: &[u8], items: &Arc<ItemData>| {
            let pos = BlockPos { x: 1, y: 2, z: 3 };
            cache.get(pos, nbt, items, || {
                reads.set(reads.get() + 1);
                (ContainerData::default(), false)
            })
        };
        for _ in 0..100 {
            get(b"old", &items);
        }
        assert_eq!(reads.get(), 1);
        get(b"new", &items);
        assert_eq!(reads.get(), 2, "new bytes are read");
        get(b"new", &Arc::new(ItemData::default()));
        assert_eq!(reads.get(), 3, "so are the same bytes with other items");
    }
}
