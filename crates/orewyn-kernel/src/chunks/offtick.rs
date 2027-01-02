//! The saves that run beside the ticks: a tick shares the changed chunks with the writer, and a
//! later one takes the results
//! ([ADR-2953](../../../../docs/adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)).

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;
use super::writer::{Batch, Done, Writer};
use crate::kernel::tick::pool::Pool;

/// The writes of one world that are under way.
#[derive(Default)]
pub(super) struct Offtick {
    writer: Option<Writer>,
    /// Batches sent and not yet taken back.
    pub(super) sent: usize,
    /// Batches taken back since the world opened.
    pub(super) done: u64,
    /// In a replay: how many batches the next tick takes back, whatever the thread does.
    pub counted: Option<u32>,
    /// The last commit of what a whole-file storage kept failed: the file lacks it.
    pub uncommitted: bool,
}

impl WorldChunks {
    /// Sends these chunks (or every changed one) to the writer, as they are now. Where the
    /// world does nothing beside its ticks, or no thread starts, they are written here.
    pub(super) fn save_beside(&mut self, pool: &Pool, only: Option<&[ChunkPos]>) {
        self.send_beside(pool, only, false);
    }

    /// [`Self::save_beside`]; `again` also sends the chunks that the writer holds an older
    /// version of. The caller writes nothing on the tick until the writer has them.
    pub(super) fn send_beside(&mut self, pool: &Pool, only: Option<&[ChunkPos]>, again: bool) {
        if !self.settings.beside_ticks {
            self.save(pool, only);
            if only.is_none() {
                self.commit_now();
            }
            return;
        }
        let Some(storage) = self.providers.storage.clone() else {
            return;
        };
        let batches = if storage.saves_whole() {
            self.hand_over_for_commit(only)
        } else {
            self.batches(only, again)
        };
        if batches.is_empty() {
            return;
        }
        if self.offtick.writer.is_none() {
            match Writer::start(Arc::clone(&storage), self.ctx.world.clone()) {
                Ok(writer) => self.offtick.writer = Some(writer),
                Err(why) => {
                    tracing::error!(
                        minecraft.world.id = %self.ctx.world,
                        exception.message = %why,
                        "the chunk writer did not start, saves run on the tick"
                    );
                    self.save(pool, only);
                    if only.is_none() {
                        self.commit_now();
                    }
                    return;
                }
            }
        }
        for batch in batches {
            self.send(batch);
        }
    }

    /// Writes the leaving chunks beside the ticks. One that changed again while it was written,
    /// by an entity that moved, say, is written here, or it might never leave.
    pub(super) fn save_leaving(&mut self, pool: &Pool, gone: &[ChunkPos]) {
        let sent = |p: &ChunkPos| {
            let e = self.entries.get(p);
            e.is_some_and(|e| e.left == Some(e.leaves_at))
        };
        let (again, first): (Vec<ChunkPos>, Vec<ChunkPos>) = gone.iter().copied().partition(sent);
        self.touch_waiting(&first);
        self.save_beside(pool, Some(&first));
        for pos in &first {
            if let Some(e) = self.entries.get_mut(pos).filter(|e| e.saving > 0) {
                e.left = Some(e.leaves_at);
            }
        }
        self.save(pool, Some(&again));
    }

    fn send(&mut self, batch: Batch) {
        for (pos, _) in &batch.versions {
            if let Some(e) = self.entries.get_mut(pos) {
                e.saving = e.saving.saturating_add(1);
            }
        }
        if let Some(writer) = &self.offtick.writer {
            writer.send(batch);
            self.offtick.sent += 1;
        }
    }

    /// Takes back the writes that are done. How many are depends on the clock, so a recording
    /// counts them and its replay waits for as many.
    pub(super) fn collect_writes(&mut self) {
        let counted = self.offtick.counted.take();
        let most = counted.map_or(usize::MAX, |n| n as usize);
        let taken = self.take_writes(most, counted.is_some());
        self.flights.log.written = u32::try_from(taken).unwrap_or(u32::MAX);
    }

    /// Waits for every write that is under way.
    pub(crate) fn finish_writes(&mut self) {
        self.take_writes(usize::MAX, true);
    }

    fn take_writes(&mut self, most: usize, wait: bool) -> usize {
        let mut taken = 0;
        while taken < most && self.offtick.sent > 0 {
            let Some(writer) = &self.offtick.writer else {
                break;
            };
            match writer.next(wait) {
                Ok(Some(done)) => {
                    self.offtick.sent -= 1;
                    self.offtick.done += 1;
                    taken += 1;
                    self.written(done.versions, done.result);
                }
                Ok(None) => break,
                Err(()) => self.lose_writer(),
            }
        }
        taken
    }

    /// The writer stopped: what it held is saved again.
    fn lose_writer(&mut self) {
        tracing::error!(
            minecraft.world.id = %self.ctx.world,
            "the chunk writer stopped, saving again"
        );
        self.offtick.writer = None;
        self.offtick.done += self.offtick.sent as u64;
        self.offtick.sent = 0;
        for e in self.entries.values_mut() {
            e.saving = 0;
            e.left = None;
        }
    }

    /// Records what storage said about these versions, of a write on the tick or beside it.
    pub(super) fn written(&mut self, versions: Vec<(ChunkPos, u64)>, result: Result<(), String>) {
        let ok = result.is_ok();
        // Only a commit states no chunk.
        if versions.is_empty() {
            self.offtick.uncommitted = !ok;
        }
        for (pos, version) in versions {
            if let Some(e) = self.entries.get_mut(&pos) {
                e.saving = e.saving.saturating_sub(1);
                if ok {
                    e.saved = version;
                } else {
                    e.left = None;
                }
            }
        }
        if let Err(why) = result {
            self.save_failures += 1;
            tracing::error!(
                minecraft.world.id = %self.ctx.world,
                exception.message = %why,
                "a save failed, trying again later"
            );
        }
    }
}

/// What a save on the tick holds until storage has answered.
pub(super) struct Now {
    pub batch: Batch,
    pub result: Option<Result<(), String>>,
}

impl Now {
    pub(super) fn done(self) -> Option<Done> {
        Some(Done {
            versions: self.batch.versions,
            result: self.result?,
        })
    }
}
