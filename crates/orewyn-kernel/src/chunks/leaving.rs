//! Which chunks leave memory, and when.

use orewyn_shared::world::ChunkPos;

use super::entry::Entry;
use super::world::WorldChunks;
use super::writes::square;

impl WorldChunks {
    /// The chunks that leave in this tick.
    pub(super) fn leaving_now(&mut self) -> Vec<ChunkPos> {
        self.due()
    }

    /// Whether a chunk that nobody wants stays, as only memory holds what it is now.
    pub(super) fn keeps(&self, e: &Entry) -> bool {
        if self.never_saves() {
            // A copy or a read-only world: a change exists only here.
            return e.written;
        }
        if self.providers.storage.is_some() {
            return false;
        }
        let entities = e.chunk.as_ref().and_then(|c| c.entities.as_ref());
        // ponytail: a chunk of a generator that writes its neighbours stays, as those that
        // stayed do not write into it again. Upgrade path: orewyn/orewyn#3367.
        e.written || entities.is_some_and(|all| !all.is_empty()) || self.writing().is_some()
    }

    /// Takes the chunks that nobody has wanted for the unload delay, in position order. A chunk
    /// that got a viewer meanwhile is no longer leaving, and one waits while it
    /// or a chunk beside it, which reads it, is to be lit again.
    fn due(&mut self) -> Vec<ChunkPos> {
        let mut gone = Vec::new();
        while let Some((due, pos)) = self.leaving.pop_first() {
            if due > self.tick {
                self.leaving.insert((due, pos));
                break;
            }
            let left = self.entries.get(&pos).is_some_and(|e| {
                !self.keeps(e) && e.wants.status().is_none() && e.leaves_at <= due
            });
            // One that is being written waits for that, so that it is written once.
            let written = self.entries.get(&pos).is_some_and(|e| e.saving);
            let waits = written || self.holds_writes(pos);
            if left && (waits || square(pos, 1).any(|near| self.relight.contains(near))) {
                self.leaving.insert((self.tick + 1, pos));
            } else if left {
                gone.push(pos);
            }
        }
        gone.sort_unstable();
        gone.dedup();
        gone
    }
}
