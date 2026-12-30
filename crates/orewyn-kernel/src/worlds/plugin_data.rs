//! `host:data`: what plugins store on chunks, blocks and entities
//! ([ADR-0424](../../../../docs/adr/ADR-0424-data-that-plugins-store.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::plugin_data::{self, MAX_CHUNK};
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos};
use uuid::Uuid;

mod entities;
mod named;
mod players;
mod rides;
pub use entities::{EntityTarget, EntityWrite};
pub(super) use named::NamedEntities;
pub(crate) use named::{NamedAttributes, NamedTags, NamedValues};
pub use players::PlayerWrite;
pub(super) use players::Players;
pub(crate) use rides::Seating;

use super::flight::Owner;
use super::share::{Limit, Share};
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
    /// The plugin that asks.
    pub plugin: String,
    /// The key.
    pub key: String,
    /// The entry as asked; empty removes the key.
    pub entry: Vec<u8>,
}

/// The writes that the kernel has not taken, as they will leave things.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    /// The values of each written world.
    pub(super) worlds: BTreeMap<String, Vec<u8>>,
    chunks: BTreeMap<(String, ChunkPos), BTreeMap<Option<BlockPos>, Vec<u8>>>,
    players: BTreeMap<Uuid, Vec<u8>>,
    /// The values of each written entity; empty also for one that is to be spawned.
    pub(super) entities: BTreeMap<EntityTarget, Vec<u8>>,
}

impl Share {
    /// Says whether one more write of `bytes` is within the limits of a plugin's tick.
    pub(super) fn write_room(&self, plugin: &str, bytes: usize) -> Result<(), String> {
        let (writes, used) = self.used(plugin, Limit::Data);
        if writes >= MAX_WRITES || used + bytes > MAX_BYTES {
            return Err(format!(
                "a plugin writes at most {MAX_WRITES} values and {MAX_BYTES} bytes in one tick"
            ));
        }
        Ok(())
    }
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
        let held = found.ok_or("the chunk is not loaded")??;
        let owner = Owner::Chunk(world, owner.chunk, owner.block);
        Ok(self.flight.load().over(&owner, held))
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
        let chunk = {
            let chunks = self.chunks.read().map_err(|_| lock_err())?;
            let chunk = chunks.get(&world).and_then(|w| w.get(&owner.chunk));
            Arc::clone(chunk.ok_or("the chunk is not loaded")?)
        };
        owner.check(&chunk)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        q.share.write_room(by.plugin, entry.len())?;
        let flight = self.flight.load();
        let owners = q
            .data
            .chunks
            .entry((world.clone(), owner.chunk))
            .or_insert_with(|| flight.over_chunk(&world, owner.chunk, (*chunk.data).clone()));
        let now = owners.get(&owner.block).map_or(&[][..], Vec::as_slice);
        let value = plugin_data::checked(now, by.plugin, key, entry)?;
        let next = plugin_data::with(now, key, value)?;
        // ponytail: adds up the blocks of the chunk for each write; keep the sum when it shows.
        let others = owners.values().map(Vec::len).sum::<usize>() - now.len();
        if others + next.len() > MAX_CHUNK {
            return Err(format!("a chunk holds at most {MAX_CHUNK} bytes"));
        }
        owners.insert(owner.block, next);
        q.share.record(by.plugin, Limit::Data, 1, entry.len());
        let write = DataWrite {
            world,
            owner,
            plugin: by.plugin.to_owned(),
            key: key.to_owned(),
            entry: entry.to_vec(),
        };
        Self::push_locked(&mut q, by, Op::Data(write));
        Ok(())
    }
}
