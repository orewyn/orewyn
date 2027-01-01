//! The chunks that wait to be sent to one client, found by position without a scan.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos};

/// Chunks in the order in which they are sent, one for each position.
#[derive(Debug, Default)]
pub struct ChunkQueue {
    /// The chunks by their turn.
    turns: BTreeMap<u64, Arc<Chunk>>,
    /// The turn of each chunk that waits.
    places: BTreeMap<ChunkPos, u64>,
    next: u64,
}

impl ChunkQueue {
    /// Queues a chunk last, in place of a queued chunk of the same position.
    pub fn push(&mut self, chunk: Arc<Chunk>) {
        if let Some(turn) = self.places.insert(chunk.pos, self.next) {
            self.turns.remove(&turn);
        }
        self.turns.insert(self.next, chunk);
        self.next += 1;
    }

    /// The next `n` chunks to send, which stay queued.
    pub(crate) fn first(&self, n: usize) -> impl Iterator<Item = &Arc<Chunk>> {
        self.turns.values().take(n)
    }

    /// Takes the next chunk to send.
    pub fn pop(&mut self) -> Option<Arc<Chunk>> {
        let (_, chunk) = self.turns.pop_first()?;
        self.places.remove(&chunk.pos);
        Some(chunk)
    }

    /// Drops the chunk of `pos`, if one waits.
    pub fn remove(&mut self, pos: ChunkPos) {
        if let Some(turn) = self.places.remove(&pos) {
            self.turns.remove(&turn);
        }
    }

    /// The chunk of `pos` that waits, to replace it in its place.
    pub fn get_mut(&mut self, pos: ChunkPos) -> Option<&mut Arc<Chunk>> {
        self.turns.get_mut(self.places.get(&pos)?)
    }

    /// Whether a chunk of `pos` waits.
    #[must_use]
    pub fn contains(&self, pos: ChunkPos) -> bool {
        self.places.contains_key(&pos)
    }

    /// How many chunks wait.
    #[must_use]
    pub fn len(&self) -> usize {
        self.turns.len()
    }

    /// Whether no chunk waits.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// Drops every chunk.
    pub fn clear(&mut self) {
        self.turns.clear();
        self.places.clear();
    }
}

#[cfg(test)]
pub(super) mod tests;
