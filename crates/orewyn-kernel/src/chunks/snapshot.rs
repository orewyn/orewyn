//! A save of every changed chunk that no tick waits for: the writer gets them as they are now,
//! and a later tick asks whether storage has them
//! ([ADR-3943](../../../../docs/adr/ADR-3943-backups-and-full-saves-write-beside-the-ticks.md)).

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

/// What one snapshot of a world holds.
pub(crate) struct Mark {
    /// The batches that the writer has done once it has written the snapshot.
    batches: u64,
    versions: Vec<(ChunkPos, u64)>,
}

impl WorldChunks {
    /// Sends every changed chunk to storage, as it is now.
    // ponytail: waits for what has to be lit again. Upgrade path: snapshot once it is lit.
    pub(crate) fn snapshot_save(&mut self, pool: &Pool) -> Mark {
        while !self.relight.is_empty() {
            self.relight(pool, true);
        }
        let all: Vec<ChunkPos> = self.entries.keys().copied().collect();
        self.touch_waiting(&all);
        let saves = self.providers.storage.is_some() && !self.never_saves();
        let entries = self.entries.iter().filter(|(_, e)| saves && e.is_unsaved());
        let versions = entries.map(|(&p, e)| (p, e.version)).collect();
        self.send_beside(pool, None, true);
        Mark {
            batches: self.offtick.done + self.offtick.sent as u64,
            versions,
        }
    }

    /// Whether the writer is done with the snapshot.
    pub(crate) fn has_written(&self, mark: &Mark) -> bool {
        // With nothing under way, also a world that was opened again has no more to write.
        self.offtick.sent == 0 || self.offtick.done >= mark.batches
    }

    /// How many chunks of the snapshot storage does not have.
    pub(crate) fn missing(&self, mark: &Mark) -> usize {
        let lacks = |(pos, version): &&(ChunkPos, u64)| {
            self.entries.get(pos).is_some_and(|e| e.saved < *version)
        };
        mark.versions.iter().filter(lacks).count() + usize::from(self.offtick.uncommitted)
    }
}
