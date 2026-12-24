//! `host:data`: what plugins store on chunks and blocks
//! ([ADR i0800](../../../../docs/adr/i0800-data-that-plugins-store.md)).

use crate::plugin::contracts::Handle;
use orewyn_shared::world::plugin_data::{self, MAX_CHUNK};
use orewyn_shared::world::tag::{Tag, binary};
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos};

use super::{Op, Sender, Worlds, lock_err};

/// The most values that one plugin writes in one tick, and the most bytes of them.
const MAX_WRITES: usize = 4096;
const MAX_BYTES: usize = 4 << 20;

/// One value to store, as it waits for the end of the tick.
#[derive(Debug)]
pub struct DataWrite {
    /// The world ID.
    pub world: String,
    /// The chunk or the block.
    pub owner: DataOwner,
    /// The key.
    pub key: String,
    /// The stored entry; `None` removes the key.
    pub value: Option<Tag>,
}

/// What holds values: a chunk, or one of its blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataOwner {
    /// The chunk that saves them.
    pub chunk: ChunkPos,
    /// The block; `None` is the chunk itself.
    pub block: Option<BlockPos>,
}

impl DataOwner {
    /// The chunk at chunk coordinates.
    #[must_use]
    pub const fn chunk(x: i32, z: i32) -> Self {
        Self {
            chunk: ChunkPos { x, z },
            block: None,
        }
    }

    /// The block at a position.
    #[must_use]
    pub fn block([x, y, z]: [i32; 3]) -> Self {
        Self {
            chunk: ChunkPos::of_block(x, z),
            block: Some(BlockPos { x, y, z }),
        }
    }

    fn check(self, chunk: &Chunk) -> Result<(), String> {
        let d = chunk.dimension;
        let outside = |b: BlockPos| b.y < d.min_y || b.y >= d.min_y.saturating_add(d.height);
        if self.block.is_some_and(outside) {
            return Err("the block is above or below the world".to_owned());
        }
        Ok(())
    }
}

impl Worlds {
    /// The values of a chunk or a block, from the loaded or the fetched chunk.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a chunk that is neither loaded nor fetched, or a block
    /// outside the height of the world.
    pub fn plugin_data(&self, world: Handle, owner: DataOwner) -> Result<Vec<u8>, String> {
        let world = self.known(world)?;
        let found = self.with_chunk(&world, owner.chunk, |c| {
            Some(
                owner
                    .check(c)
                    .map(|()| c.data.get(&owner.block).cloned().unwrap_or_default()),
            )
        });
        found.ok_or("the chunk is not loaded")?
    }

    /// Asks to set or remove one key of a loaded chunk or block at the end of the tick.
    ///
    /// # Errors
    ///
    /// As [`plugin_data::checked`], a chunk that is not loaded, or a limit that is passed.
    pub fn set_plugin_data(
        &self,
        by: &Sender<'_>,
        world: Handle,
        owner: DataOwner,
        key: &str,
        entry: &[u8],
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let (mut now, others) = {
            let chunks = self.chunks.read().map_err(|_| lock_err())?;
            let chunk = chunks.get(&world).and_then(|w| w.get(&owner.chunk));
            let chunk = chunk.ok_or("the chunk is not loaded")?;
            owner.check(chunk)?;
            let others: usize = chunk
                .data
                .iter()
                .filter(|(block, _)| **block != owner.block)
                .map(|(_, bytes)| bytes.len())
                .sum();
            let now = chunk.data.get(&owner.block).cloned().unwrap_or_default();
            (now, others)
        };
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let (mut writes, mut bytes) = (0, entry.len());
        // The writes of this tick that wait, so that they count and their sharing holds.
        // ponytail: a walk over the queue for each write; index it by owner when it shows.
        for (who, op) in &q.ops {
            let Op::Data(waiting) = op else {
                continue;
            };
            if who.0 == by.plugin {
                writes += 1;
                bytes += waiting.value.as_ref().map_or(0, size);
            }
            if waiting.world == world && waiting.owner == owner {
                now = plugin_data::with(&now, &waiting.key, waiting.value.clone())?;
            }
        }
        if writes >= MAX_WRITES || bytes > MAX_BYTES {
            return Err(format!(
                "a plugin writes at most {MAX_WRITES} values and {MAX_BYTES} bytes in one tick"
            ));
        }
        let value = plugin_data::checked(&now, by.plugin, key, entry)?;
        if others + plugin_data::with(&now, key, value.clone())?.len() > MAX_CHUNK {
            return Err(format!("a chunk holds at most {MAX_CHUNK} bytes"));
        }
        let key = key.to_owned();
        let write = DataWrite {
            world,
            owner,
            key,
            value,
        };
        Self::push_locked(&mut q, by, Op::Data(write));
        Ok(())
    }
}

/// The bytes that a waiting value takes.
fn size(value: &Tag) -> usize {
    match value {
        Tag::Compound(c) => binary::write(c).len(),
        _ => 0,
    }
}
