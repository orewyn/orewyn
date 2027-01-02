//! Saving to a storage that rewrites one file for all chunks: the tick hands it the changed
//! chunks, which it keeps in memory, and the file is written once for each save interval, beside
//! the ticks ([ADR-3229](../../../../docs/adr/ADR-3229-a-whole-file-world-is-written-from-a-snapshot.md)).

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;
use super::writer::Batch;
use crate::model::world_storage::WorldStorage;

impl WorldChunks {
    /// The storage whose file is written by a commit, if it may be written now.
    fn commits(&self) -> Option<&Arc<dyn WorldStorage>> {
        let storage = self.providers.storage.as_ref()?;
        (storage.saves_whole() && !self.never_saves() && !self.backing_up).then_some(storage)
    }

    /// Hands these changed chunks (or all of them) to storage, which has them from now on.
    pub(super) fn hand_over(&mut self, only: Option<&[ChunkPos]>) {
        let Some(storage) = self.providers.storage.clone() else {
            return;
        };
        for batch in self.batches(only, true) {
            match storage.keep(&self.ctx.world, &batch.chunks) {
                Ok(()) => {
                    for (pos, version) in batch.versions {
                        if let Some(e) = self.entries.get_mut(&pos) {
                            e.saved = version;
                        }
                    }
                }
                Err(why) => self.written(batch.versions, Err(why)),
            }
        }
    }

    /// [`Self::hand_over`], and the batch that writes the file when these are all the chunks: a
    /// leaving chunk waits in memory for the next interval.
    pub(super) fn hand_over_for_commit(&mut self, only: Option<&[ChunkPos]>) -> Vec<Batch> {
        self.hand_over(only);
        let commit = only.is_none() && self.commits().is_some();
        commit.then(Batch::commit).into_iter().collect()
    }

    /// Writes the file on this thread.
    pub(super) fn commit_now(&mut self) {
        let Some(storage) = self.commits() else {
            return;
        };
        let result = storage.commit(&self.ctx.world);
        self.written(Vec::new(), result);
    }

    /// The saves that failed since the last call.
    pub(crate) fn take_save_failures(&mut self) -> u64 {
        std::mem::take(&mut self.save_failures)
    }

    /// How many changed chunks storage does not have, of those that it should.
    pub(crate) fn unsaved(&self) -> usize {
        if self.providers.storage.is_none() || self.never_saves() {
            return 0;
        }
        let changed = self.entries.values().filter(|e| e.is_unsaved()).count();
        changed + usize::from(self.offtick.uncommitted)
    }
}
