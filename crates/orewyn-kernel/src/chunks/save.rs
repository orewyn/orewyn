//! Saving changed chunks, and unloading the ones that nobody watches.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::{Chunk, ChunkPos};

use super::entry::Entry;
use super::offtick::Now;
use super::world::{Report, WorldChunks};
use super::writer::Batch;
use crate::kernel::tick::pool::Pool;
use crate::model::saving::{Held, Saving};

/// Chunks that one storage call saves.
const SAVE_BATCH: usize = 32;

impl WorldChunks {
    /// The changed chunks that no write holds, so that a chunk has one write under way at
    /// most; `again` takes those too, for a snapshot.
    fn dirty(&self, only: Option<&[ChunkPos]>, again: bool) -> Vec<(ChunkPos, u64, Arc<Chunk>)> {
        let changed = |(p, e): (&ChunkPos, &Entry)| {
            let chunk = e.chunk.as_ref()?;
            (e.is_unsaved() && (again || e.saving == 0)).then(|| (*p, e.version, Arc::clone(chunk)))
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

    /// What only the world holds of a chunk, which a save writes with it.
    fn held(&self, pos: ChunkPos) -> Held {
        // Only a chunk that reached `full` has handed its falling blocks to the world.
        let full = self.entries.get(&pos).is_some_and(|e| e.reported);
        Held {
            ticks: self.held_ticks(pos),
            inhabited_time: self.held_inhabited(pos),
            falling: self.falls.saved(pos).filter(|_| full),
            minecarts: self.carts.saved(pos).filter(|_| full),
            boats: self.boats.saved(pos).filter(|_| full),
        }
    }

    /// A copy of a chunk with what only the world holds written into it.
    pub(super) fn to_save(&self, pos: ChunkPos, chunk: &Chunk) -> Chunk {
        let mut chunk = chunk.clone();
        self.held(pos).apply(&mut chunk);
        chunk
    }

    /// Marks the chunks whose ticks wait as changed: their delays count from the save.
    pub(super) fn touch_waiting(&mut self, chunks: &[ChunkPos]) {
        // With nothing to save to, a save must not make a chunk look changed: it would stay.
        if self.providers.storage.is_none() && self.template.is_none() {
            return;
        }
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

    /// The changed ones of these chunks (or of all), in the batches that storage takes.
    pub(super) fn batches(&self, only: Option<&[ChunkPos]>, again: bool) -> Vec<Batch> {
        let Some(storage) = &self.providers.storage else {
            return Vec::new();
        };
        if self.settings.read_only || self.backing_up {
            return Vec::new();
        }
        let snapshot = self.dirty(only, again);
        // A format that rewrites whole files takes them all at once.
        let size = if storage.saves_whole() || storage.rewrites_regions() {
            snapshot.len().max(1)
        } else {
            SAVE_BATCH
        };
        snapshot
            .chunks(size)
            .map(|part| Batch {
                chunks: part
                    .iter()
                    .map(|(p, _, c)| Saving {
                        chunk: Arc::clone(c),
                        held: self.held(*p),
                    })
                    .collect(),
                versions: part.iter().map(|(p, v, _)| (*p, *v)).collect(),
            })
            .collect()
    }

    /// Writes these chunks (or every changed one) as pool jobs on a snapshot, waits for them
    /// and records what was saved. A save that fails is logged; the chunk stays changed and is
    /// tried again.
    pub(super) fn save(&mut self, pool: &Pool, only: Option<&[ChunkPos]>) {
        let Some(storage) = self.providers.storage.clone() else {
            return;
        };
        if storage.saves_whole() {
            self.hand_over(only);
            return;
        }
        let mut batches: Vec<Now> = self
            .batches(only, false)
            .into_iter()
            .map(|batch| Now {
                batch,
                result: None,
            })
            .collect();
        if batches.is_empty() {
            return;
        }
        // A region file must not be written by two saves at once.
        if storage.rewrites_regions() {
            self.finish_writes();
        }
        let world = self.ctx.world.clone();
        pool.map(&mut batches, |b| {
            b.result = Some(storage.save_shared(&world, &b.batch.chunks));
        });
        for done in batches.into_iter().filter_map(Now::done) {
            self.written(done.versions, done.result);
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

    /// Saves what is due to be saved, and drops the chunks `gone` once storage has them.
    pub(crate) fn unload_and_save(
        &mut self,
        pool: &Pool,
        gone: Vec<ChunkPos>,
        report: &mut Report,
    ) {
        let s = &self.settings;
        if self.autosave && s.save_interval > 0 && self.tick.is_multiple_of(s.save_interval) {
            self.save_beside(pool, None);
        }
        if gone.is_empty() {
            return;
        }
        self.save_leaving(pool, &gone);
        for pos in self.pack_leaving(pool, gone) {
            // What only memory holds may have been written since the chunk was due.
            if self.entries.get(&pos).is_some_and(|e| self.keeps(e)) {
                continue;
            }
            let unsaving = self.providers.storage.is_none() || self.never_saves();
            let clean = self
                .entries
                .get(&pos)
                .is_some_and(|e| unsaving || !e.is_unsaved());
            if !clean {
                // Storage has not confirmed it: it is looked at again in the next tick.
                self.leaving.insert((self.tick, pos));
            } else if let Some(e) = self.entries.remove(&pos) {
                self.note_simulated(pos);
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

    /// Has storage keep a spawn point that was set while the world runs.
    pub(crate) fn keep_spawn(
        &self,
        (x, y, z): (f64, f64, f64),
        rotation: [f32; 2],
    ) -> Result<(), String> {
        let storage = self.providers.storage.as_ref();
        let Some(storage) = storage.filter(|_| !self.never_saves()) else {
            return Ok(());
        };
        #[allow(clippy::cast_possible_truncation, reason = "a spawn point is in range")]
        let block = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
        storage.keep_spawn(&self.ctx.world, block, rotation)
    }

    /// A copy or a read-only world: no change of a chunk ever reaches storage.
    pub(super) fn never_saves(&self) -> bool {
        self.template.is_some() || self.settings.read_only
    }

    /// The space left where this world is saved; `None` for a world that is never saved.
    pub(crate) fn usable_space(&self) -> Option<u64> {
        let storage = self.providers.storage.as_ref()?;
        if self.never_saves() {
            return None;
        }
        storage.usable_space(&self.ctx.world)
    }

    /// Saves every changed chunk and waits until storage has each one. Returns how long it took.
    pub fn flush(&mut self, pool: &Pool) -> Duration {
        let started = SystemClock.now();
        // What waits to be lit again would keep its old light.
        while !self.relight.is_empty() {
            self.relight(pool, true);
        }
        let all: Vec<ChunkPos> = self.entries.keys().copied().collect();
        self.finish_writes();
        self.touch_waiting(&all);
        self.save(pool, None);
        self.commit_now();
        SystemClock.since(started)
    }
}
