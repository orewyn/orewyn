//! Saving changed chunks, and unloading the ones that nobody watches.

use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::{Chunk, ChunkPos};

use super::entry::Entry;
use super::world::{Report, WorldChunks};
use crate::kernel::tick::pool::Pool;

/// Chunks that one storage call saves.
const SAVE_BATCH: usize = 32;

struct Batch {
    chunks: Vec<Chunk>,
    versions: Vec<(ChunkPos, u64)>,
    result: Option<Result<(), String>>,
}

impl WorldChunks {
    fn dirty(&self, only: Option<&[ChunkPos]>) -> Vec<(ChunkPos, u64, Arc<Chunk>)> {
        let changed = |(p, e): (&ChunkPos, &Entry)| {
            let chunk = e.chunk.as_ref()?;
            (!e.failed && e.version != e.saved).then(|| (*p, e.version, Arc::clone(chunk)))
        };
        match only {
            None => self.entries.iter().filter_map(changed).collect(),
            Some(only) => only
                .iter()
                .filter_map(|p| self.entries.get_key_value(p))
                .filter_map(changed)
                .collect(),
        }
    }

    /// A copy of a chunk with what only the world holds written into it.
    pub(super) fn to_save(&self, pos: ChunkPos, chunk: &Chunk) -> Chunk {
        let mut chunk = chunk.clone();
        self.save_ticks(pos, &mut chunk);
        self.save_inhabited(pos, &mut chunk);
        // Only a chunk that reached `full` has handed its falling blocks to the world.
        if self.entries.get(&pos).is_some_and(|e| e.reported) {
            self.falls.save(pos, &mut chunk);
            self.carts.save(pos, &mut chunk);
            self.boats.save(pos, &mut chunk);
        }
        chunk
    }

    /// Marks the chunks whose ticks wait as changed: their delays count from the save.
    fn touch_waiting(&mut self, chunks: &[ChunkPos]) {
        // A copy keeps a changed chunk in memory, which the time alone is no reason for.
        if !self.never_saves() {
            self.touch_inhabited(chunks);
        }
        if self.settings.read_only {
            return;
        }
        for &pos in chunks {
            if self.has_waiting_ticks(pos) {
                self.touch(pos);
            }
        }
    }

    /// Writes these chunks (or every changed one) as pool jobs on a snapshot, and records what
    /// was saved. A save that fails is logged; the chunk stays changed and is tried again.
    fn save(&mut self, pool: &Pool, only: Option<&[ChunkPos]>) {
        let Some(storage) = self.providers.storage.clone() else {
            return;
        };
        if self.settings.read_only || self.backing_up {
            return;
        }
        let snapshot = self.dirty(only);
        // A format that rewrites whole files takes them all at once.
        let size = if storage.saves_whole() || storage.rewrites_regions() {
            snapshot.len().max(1)
        } else {
            SAVE_BATCH
        };
        let mut batches: Vec<Batch> = snapshot
            .chunks(size)
            .map(|part| Batch {
                chunks: part.iter().map(|(p, _, c)| self.to_save(*p, c)).collect(),
                versions: part.iter().map(|(p, v, _)| (*p, *v)).collect(),
                result: None,
            })
            .collect();
        let world = self.ctx.world.clone();
        pool.map(&mut batches, |b| {
            b.result = Some(storage.save(&world, &b.chunks));
        });
        for b in batches {
            match b.result {
                Some(Ok(())) => {
                    for (pos, version) in b.versions {
                        if let Some(e) = self.entries.get_mut(&pos) {
                            e.saved = version;
                        }
                    }
                }
                Some(Err(why)) => {
                    self.save_failures += 1;
                    tracing::error!(
                        minecraft.world.id = %self.ctx.world,
                        exception.message = %why,
                        "a save failed, trying again later"
                    );
                }
                None => {}
            }
        }
    }

    /// Whether the next tick of this world writes its changed chunks.
    pub(crate) fn saves_next_tick(&self) -> bool {
        let every = self.settings.save_interval;
        self.providers.storage.is_some()
            && self.autosave
            && !self.never_saves()
            && every > 0
            && (self.tick + 1).is_multiple_of(every)
    }

    /// Marks a chunk as changed, so that it is saved again.
    pub(crate) fn touch(&mut self, pos: ChunkPos) {
        if let Some(e) = self.entries.get_mut(&pos) {
            e.version += 1;
            e.written = true;
        }
    }

    /// The chunks that leave in this tick.
    pub(super) fn leaving_now(&mut self) -> Vec<ChunkPos> {
        // ponytail: with no storage a chunk is never dropped, so nothing that changed is lost.
        // Upgrade path: drop chunks that the generator can make again.
        if self.providers.storage.is_none() && self.template.is_none() {
            self.leaving.clear();
            return Vec::new();
        }
        self.due()
    }

    /// Saves what is due to be saved, and drops the chunks `gone` once storage has them.
    pub(crate) fn unload_and_save(
        &mut self,
        pool: &Pool,
        gone: Vec<ChunkPos>,
        report: &mut Report,
    ) {
        let s = &self.settings;
        if self.autosave && s.save_interval > 0 && self.tick.is_multiple_of(s.save_interval) {
            self.save(pool, None);
        }
        if gone.is_empty() {
            return;
        }
        self.touch_waiting(&gone);
        self.save(pool, Some(&gone));
        for pos in gone {
            // A copy or a read-only world keeps what was written since the chunk was due.
            if self.never_saves() && self.entries.get(&pos).is_some_and(|e| e.written) {
                continue;
            }
            let unsaved = self.never_saves() || self.entries.get(&pos).is_some_and(|e| e.failed);
            let clean = self
                .entries
                .get(&pos)
                .is_some_and(|e| unsaved || e.version == e.saved);
            if !clean {
                // The save failed: it is tried again in the next tick.
                self.leaving.insert((self.tick, pos));
            } else if let Some(e) = self.entries.remove(&pos) {
                self.close_ticks(pos);
                self.close_inhabited(pos);
                self.close_moving(pos);
                self.falls.close(pos);
                self.carts.close(pos);
                self.boats.close(pos);
                self.placed.remove(&pos);
                self.populated.remove(&pos);
                self.circuits.close(pos);
                if e.reported {
                    report.unloaded.push(pos);
                }
            }
        }
    }

    /// A copy or a read-only world: no change of a chunk ever reaches storage.
    pub(super) fn never_saves(&self) -> bool {
        self.template.is_some() || self.settings.read_only
    }

    /// Takes the chunks that nobody has wanted for the unload delay, in position order. A chunk
    /// that got a viewer meanwhile is no longer leaving.
    fn due(&mut self) -> Vec<ChunkPos> {
        let mut gone = Vec::new();
        while let Some((due, pos)) = self.leaving.pop_first() {
            if due > self.tick {
                self.leaving.insert((due, pos));
                break;
            }
            let left = self.entries.get(&pos).is_some_and(|e| {
                // In a copy or a read-only world a change exists only here.
                let kept = self.never_saves() && e.written;
                !kept && e.wants.status().is_none() && e.leaves_at <= due
            });
            if left {
                gone.push(pos);
            }
        }
        gone.sort_unstable();
        gone.dedup();
        gone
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
        self.dirty(None).len()
    }

    /// The space left where this world is saved; `None` for a world that is never saved.
    pub(crate) fn usable_space(&self) -> Option<u64> {
        let storage = self.providers.storage.as_ref()?;
        if self.never_saves() {
            return None;
        }
        storage.usable_space(&self.ctx.world)
    }

    /// Saves every changed chunk, at shutdown. Returns how long it took.
    pub fn flush(&mut self, pool: &Pool) -> Duration {
        let started = crate::kernel::replay::clock::now();
        let all: Vec<ChunkPos> = self.entries.keys().copied().collect();
        self.touch_waiting(&all);
        self.save(pool, None);
        started.elapsed()
    }
}
