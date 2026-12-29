//! How long players have stayed near each chunk, vanilla's `InhabitedTime`, which the local
//! difficulty grows with.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;

/// The times of the chunks that were counted since they loaded. Every other loaded chunk
/// holds its time in the data that it was loaded with. A clone is cheap, for the plugins.
pub(crate) type Times = imbl::OrdMap<ChunkPos, u64>;

#[derive(Debug, Default)]
pub(super) struct Inhabited {
    times: Times,
    /// Counted since the last save that asked for them.
    unsaved: BTreeSet<ChunkPos>,
}

impl WorldChunks {
    /// Adds `ticks` to the time of each of these loaded chunks.
    pub(crate) fn inhabit(&mut self, chunks: &[ChunkPos], ticks: u64) {
        for &pos in chunks {
            let Some(chunk) = self.full_entry(pos) else {
                continue;
            };
            let time = self.inhabited.times.get(&pos).copied();
            let time = time.unwrap_or_else(|| chunk.inhabited_time());
            self.inhabited.times.insert(pos, time.saturating_add(ticks));
            self.inhabited.unsaved.insert(pos);
        }
    }

    /// The inhabited time of a loaded chunk, 0 for any other, as vanilla.
    pub(crate) fn inhabited_time(&self, pos: ChunkPos) -> u64 {
        let counted = self.inhabited.times.get(&pos).copied();
        counted
            .or_else(|| self.full_entry(pos).map(|c| c.inhabited_time()))
            .unwrap_or(0)
    }

    pub(crate) fn inhabited_times(&self) -> Times {
        self.inhabited.times.clone()
    }

    /// The counted time of a chunk that is about to be saved.
    pub(super) fn held_inhabited(&self, pos: ChunkPos) -> Option<u64> {
        self.inhabited.times.get(&pos).copied()
    }

    /// Marks those of these chunks whose time grew as changed. Time alone does not rewrite a
    /// chunk at each autosave: it is saved when the chunk unloads and at a flush.
    pub(super) fn touch_inhabited(&mut self, chunks: &[ChunkPos]) {
        for &pos in chunks {
            if self.inhabited.unsaved.remove(&pos) {
                self.touch(pos);
            }
        }
    }

    pub(super) fn close_inhabited(&mut self, pos: ChunkPos) {
        self.inhabited.times.remove(&pos);
        self.inhabited.unsaved.remove(&pos);
    }
}
