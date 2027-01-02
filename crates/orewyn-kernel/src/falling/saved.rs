//! The blocks in the air as their chunks hold them: taken up, saved, dropped and taken away.

use orewyn_shared::world::{Chunk, ChunkPos, SavedFall};

use super::{Faller, Fallers, chunk_at};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;

impl Fallers {
    /// Takes away the blocks in the air whose saved entity `gone` picks by its NBT. Returns
    /// their chunks, which have a change to save.
    pub(crate) fn take_where(&mut self, gone: impl Fn(&[u8]) -> bool) -> Vec<ChunkPos> {
        let ids: Vec<u64> = self
            .all
            .iter()
            .filter(|(_, f)| gone(&f.nbt))
            .map(|(&id, _)| id)
            .collect();
        let chunk_of = |id: &u64| self.all.get(id).map(|f| chunk_at(f.position));
        let touched = ids.iter().filter_map(chunk_of).collect();
        for id in ids {
            self.remove(id);
        }
        touched
    }

    /// Takes up the falling blocks of a chunk that reached `full`.
    pub(crate) fn open(&mut self, falls: &[SavedFall]) {
        for f in falls {
            self.add(Faller {
                state: f.state,
                position: f.position.into(),
                velocity: f.motion.into(),
                fuse: f.fuse,
                owner: None,
                gravity: Gravity::stored(&f.nbt),
                time: f.time,
                column: 0,
                distance: 0.0,
                slowed: None,
                nbt: f.nbt.clone(),
            });
        }
    }

    /// Every block in the air as chunk data holds it.
    pub(crate) fn all_saved(&self) -> impl Iterator<Item = SavedFall> {
        self.all.values().map(Faller::saved)
    }

    /// Whether a chunk has or had a falling block since it loaded.
    pub(crate) fn tracks(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    /// Writes the falling blocks of a chunk into the copy that is saved.
    pub(crate) fn save(&self, pos: ChunkPos, chunk: &mut Chunk) {
        if let Some(saved) = self.saved(pos) {
            chunk.falling = Some(saved);
        }
    }

    /// The falling blocks of a chunk as chunk data holds them; `None` leaves the chunk's.
    pub(crate) fn saved(&self, pos: ChunkPos) -> Option<Vec<SavedFall>> {
        let ids = self.chunks.get(&pos)?;
        let saved = ids.iter().filter_map(|id| self.all.get(id));
        Some(saved.map(Faller::saved).collect())
    }

    /// Drops the falling blocks of a chunk that left memory.
    pub(crate) fn close(&mut self, pos: ChunkPos) {
        for id in self.chunks.remove(&pos).unwrap_or_default() {
            self.all.remove(&id);
        }
    }
}

impl WorldChunks {
    /// Takes up the falling blocks of a chunk that reached `full`.
    pub(crate) fn open_falls(&mut self, pos: ChunkPos) {
        if let Some(chunk) = self.full(pos)
            && let Some(falls) = &chunk.falling
        {
            self.falls.open(falls);
        }
    }
}
