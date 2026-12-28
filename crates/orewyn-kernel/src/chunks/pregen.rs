//! What the pre-generation of a world asks of its chunks: they are wanted with no viewer, after
//! everything that a player waits for, and leave memory soon after they are done.

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;

/// Ticks that a finished chunk stays, so that it still serves the chunks beside it that are
/// generated next, and no longer: a long run does not fill the memory.
const LINGER: u64 = 40;

impl WorldChunks {
    /// Whether what is generated here reaches storage.
    pub(crate) fn keeps_generated(&self) -> bool {
        self.providers.storage.is_some() && !self.never_saves()
    }

    /// Wants these chunks at `full` as one request, behind every chunk that a player is near.
    pub(crate) fn request(&mut self, chunks: &[ChunkPos]) {
        for chunk in chunks {
            self.pin_at(*chunk, Some(u64::MAX));
        }
        self.place_around(chunks);
    }

    /// Takes a request back.
    pub(crate) fn withdraw(&mut self, chunk: ChunkPos) {
        self.unpin_after(chunk, LINGER.min(self.settings.unload_delay));
    }

    /// Whether a requested chunk is done: `Some(true)` at `full`, `Some(false)` when storage
    /// failed for it or a step that it needs keeps failing, `None` while it is still on its
    /// way.
    pub(crate) fn settled(&self, chunk: ChunkPos) -> Option<bool> {
        if self.full(chunk).is_some() {
            return Some(true);
        }
        let lost = self.entries.get(&chunk)?.failed || self.held_up(chunk);
        lost.then_some(false)
    }

    /// Whether some chunk could not be loaded or generated, which can hold up those beside it.
    pub(crate) fn any_failed(&self) -> bool {
        self.entries.values().any(|e| e.failed)
    }
}
