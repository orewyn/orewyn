//! Writes of plugins to chunks that no player is near: the chunks load for them, and a write
//! to a chunk that storage has not read, or that the generator has not finished, waits for it
//! ([ADR-0249](../../../../docs/adr/ADR-0249-writes-to-unloaded-chunks-of-temporary-worlds.md)).

use orewyn_shared::world::behaviour::Flags;
use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::entry::Entry;
use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

/// The most chunks of one world that wait for the generator with writes.
const MAX_WAITING: usize = 256;
/// The most writes of one world that wait for the generator.
const MAX_HELD: usize = 1 << 18;

/// One write of a plugin.
pub(crate) enum Write {
    /// A block state, and what reacts to it.
    Block(Pos, u32, Flags),
    /// A block entity.
    Entity(Pos, Vec<u8>),
    /// The biome of a block.
    Biome(Pos, u32),
}

/// The writes that wait, by chunk, each list in the order that it was asked in.
#[derive(Default)]
pub(super) struct Held {
    chunks: BTreeMap<ChunkPos, Vec<Write>>,
    /// The chunks of those that are pinned until the generator has finished them.
    pinned: BTreeSet<ChunkPos>,
    writes: usize,
}

impl WorldChunks {
    /// Loads the chunks that these blocks are in, so that a write reaches them before any
    /// player does. A world with storage writes only to the chunks that are loaded.
    pub(crate) fn load_for_write(&mut self, pool: &Pool, blocks: impl Iterator<Item = Pos>) {
        if self.providers.storage.is_some() {
            return;
        }
        for [x, _, z] in blocks {
            let pos = ChunkPos::of_block(x, z);
            self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                Entry::default()
            });
        }
        self.load(pool);
    }

    /// Keeps a write whose chunk storage has still to read, or the generator to finish. Gives
    /// back a write that is not to wait.
    pub(crate) fn hold(&mut self, write: Write) -> Option<Write> {
        let (Write::Block([x, _, z], ..)
        | Write::Entity([x, _, z], _)
        | Write::Biome([x, _, z], _)) = &write;
        let pos = ChunkPos::of_block(*x, *z);
        let new = !self.held.chunks.contains_key(&pos);
        // A chunk that the generator has to make waits for all of it.
        let made =
            self.makes_for_writes() && !(new && (self.full(pos).is_some() || self.failed(pos)));
        if new && !made && !self.loading(pos) {
            return Some(write);
        }
        let crowded = new && made && self.held.pinned.len() >= MAX_WAITING;
        if self.held.writes >= MAX_HELD || crowded {
            tracing::debug!(
                minecraft.world.id = %self.ctx.world,
                minecraft.world.chunk.position = ?pos,
                "too many writes wait for a chunk; one was left out"
            );
            return None;
        }
        if new && made {
            self.held.pinned.insert(pos);
            self.pin(pos);
        }
        self.held.writes += 1;
        self.held.chunks.entry(pos).or_default().push(write);
        None
    }

    /// Takes the writes whose chunks are ready for them, or never will be.
    pub(crate) fn take_held(&mut self) -> Vec<Write> {
        let ready = |p: &ChunkPos| {
            if self.held.pinned.contains(p) {
                self.full(*p).is_some() || self.failed(*p)
            } else {
                !self.loading(*p)
            }
        };
        let done: Vec<ChunkPos> = self.held.chunks.keys().copied().filter(ready).collect();
        let mut out = Vec::new();
        for pos in done {
            if self.held.pinned.remove(&pos) {
                self.unpin(pos);
            }
            out.extend(self.held.chunks.remove(&pos).unwrap_or_default());
        }
        self.held.writes -= out.len();
        out
    }

    /// Loads the chunks that writes wait for before it returns, and has the generator finish
    /// those that wait for it, for a save that cannot wait for later ticks.
    pub(crate) fn load_held(&mut self, pool: &Pool) {
        if self.held.chunks.is_empty() {
            return;
        }
        let held: Vec<ChunkPos> = self.held.chunks.keys().copied().collect();
        self.load_now(pool, &held);
        let made: Vec<ChunkPos> = self.held.pinned.iter().copied().collect();
        if !made.is_empty() {
            self.settle(pool, &made);
        }
    }

    /// Whether a write waits for this chunk, so that it must not leave.
    pub(super) fn holds_writes(&self, pos: ChunkPos) -> bool {
        self.held.chunks.contains_key(&pos)
    }

    /// Whether the generator makes a chunk for a write to it: a world with storage writes to
    /// what it holds.
    fn makes_for_writes(&self) -> bool {
        self.providers.storage.is_none() && self.providers.generator.is_some()
    }

    pub(super) fn failed(&self, pos: ChunkPos) -> bool {
        self.entries.get(&pos).is_some_and(|e| e.failed)
    }
}
