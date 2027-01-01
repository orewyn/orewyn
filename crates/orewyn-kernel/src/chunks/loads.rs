//! The reads of one world that are under way on the threads beside the ticks.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use orewyn_shared::world::{Chunk, ChunkPos};

use super::packed::Held;
use super::template::Template;
use crate::kernel::tick::pool::Pool;
use crate::model::world_storage::WorldStorage;

/// Positions that one storage call loads.
const LOAD_BATCH: usize = 16;

/// What a read gave: a chunk for each position that it holds one for.
pub(super) type Read = Result<Vec<Option<Arc<Chunk>>>, String>;

/// Where the chunks of a world are read from: the held ones first, then what is behind them.
#[derive(Clone)]
pub(super) struct Source {
    pub held: Held,
    pub behind: Behind,
}

/// What a chunk that is not held is read from.
#[derive(Clone)]
pub(super) enum Behind {
    /// The world has no storage: it holds nothing else.
    Nothing,
    Storage(Arc<dyn WorldStorage>, String),
    Template(Arc<Template>),
}

impl Behind {
    fn read(&self, positions: &[ChunkPos]) -> Read {
        match self {
            Self::Nothing => Ok(vec![None; positions.len()]),
            Self::Template(template) => template.chunks(positions),
            Self::Storage(storage, world) => storage.load_shared(world, positions),
        }
    }
}

impl Source {
    fn read(&self, positions: &[ChunkPos]) -> Read {
        let others: Vec<ChunkPos> = positions
            .iter()
            .filter(|p| !self.held.contains_key(*p))
            .copied()
            .collect();
        if others.len() == positions.len() {
            return self.behind.read(positions);
        }
        let found = self.behind.read(&others)?;
        if found.len() != others.len() {
            return Err("the wrong number of chunks came back".to_owned());
        }
        let mut found = found.into_iter();
        positions
            .iter()
            .map(|pos| match self.held.get(pos) {
                Some(held) => held.unpack().map(|c| Some(Arc::new(c))),
                None => Ok(found.next().flatten()),
            })
            .collect()
    }

    /// Reads these batches on the pool and waits for them.
    pub(super) fn read_batches(
        &self,
        pool: &Pool,
        batches: &[Vec<ChunkPos>],
    ) -> Vec<(Vec<ChunkPos>, Read)> {
        let mut jobs: Vec<(&[ChunkPos], Option<Read>)> =
            batches.iter().map(|b| (b.as_slice(), None)).collect();
        pool.map(&mut jobs, |(positions, out)| {
            *out = Some(self.read(positions));
        });
        jobs.into_iter()
            .filter_map(|(positions, out)| Some((positions.to_vec(), out?)))
            .collect()
    }
}

pub(super) fn batches(positions: &[ChunkPos]) -> Vec<Vec<ChunkPos>> {
    positions.chunks(LOAD_BATCH).map(<[_]>::to_vec).collect()
}

/// One batch that a thread has read, with the number of the ask of each position.
struct Done {
    asked: Vec<(ChunkPos, u64)>,
    read: Read,
}

/// The chunks that were asked for and not yet applied.
pub(super) struct Loads {
    /// The number of the ask that each position waits for.
    out: BTreeMap<ChunkPos, u64>,
    asks: u64,
    finished: Arc<Mutex<Vec<Done>>>,
    /// Held for reading while a thread reads storage, and `false` once the world is gone, so
    /// that no read is under way or starts after that.
    open: Arc<RwLock<bool>>,
    /// In a replay: what the next tick applies.
    script: Option<Vec<ChunkPos>>,
}

impl Default for Loads {
    fn default() -> Self {
        Self {
            out: BTreeMap::new(),
            asks: 0,
            finished: Arc::default(),
            open: Arc::new(RwLock::new(true)),
            script: None,
        }
    }
}

impl Loads {
    /// Makes the next tick apply these, whatever the threads do.
    pub(super) fn follow(&mut self, loaded: Vec<(i32, i32)>) {
        self.script = Some(loaded.into_iter().map(|(x, z)| ChunkPos { x, z }).collect());
    }

    /// [`Loads::follow`] for a round between two ticks: returns what the next tick applies,
    /// for [`Loads::restore_script`].
    pub(super) fn swap_script(&mut self, loaded: Option<Vec<(i32, i32)>>) -> Option<Vec<ChunkPos>> {
        let next = self.script.take();
        if let Some(loaded) = loaded {
            self.follow(loaded);
        }
        next
    }

    pub(super) fn restore_script(&mut self, next: Option<Vec<ChunkPos>>) {
        self.script = next;
    }

    /// Hands the positions that are not out already to the threads. In a replay they are only
    /// noted, and read by the tick that applies them.
    pub(super) fn ask(&mut self, pool: &Pool, source: &Source, positions: &[ChunkPos]) {
        let new: Vec<ChunkPos> = positions
            .iter()
            .filter(|p| !self.out.contains_key(p))
            .copied()
            .collect();
        for batch in batches(&new) {
            self.asks += 1;
            let asked: Vec<(ChunkPos, u64)> = batch.iter().map(|p| (*p, self.asks)).collect();
            self.out.extend(asked.iter().copied());
            if self.script.is_some() {
                continue;
            }
            let source = source.clone();
            let finished = Arc::downgrade(&self.finished);
            let open = Arc::clone(&self.open);
            let wake = Arc::clone(pool.wake());
            pool.beside(move || {
                let open = open.read().unwrap_or_else(PoisonError::into_inner);
                let Some(finished) = finished.upgrade().filter(|_| *open) else {
                    return;
                };
                let read = source.read(&batch);
                let mut finished = finished.lock().unwrap_or_else(PoisonError::into_inner);
                finished.push(Done { asked, read });
                drop(finished);
                wake.raise();
            });
        }
    }

    /// What the threads have read, without what is no longer waited for.
    pub(super) fn finished(&mut self) -> Vec<(Vec<ChunkPos>, Read)> {
        let mut finished = self.finished.lock().unwrap_or_else(PoisonError::into_inner);
        let done = std::mem::take(&mut *finished);
        drop(finished);
        done.into_iter()
            .map(|Done { asked, mut read }| {
                let waited: Vec<bool> = asked
                    .iter()
                    .map(|(pos, ask)| self.out.get(pos) == Some(ask))
                    .collect();
                let positions: Vec<ChunkPos> = asked
                    .iter()
                    .zip(&waited)
                    .filter_map(|((pos, _), waited)| waited.then_some(*pos))
                    .collect();
                for pos in &positions {
                    self.out.remove(pos);
                }
                if let Ok(chunks) = &mut read
                    && chunks.len() == waited.len()
                {
                    let mut waited = waited.iter();
                    chunks.retain(|_| waited.next() == Some(&true));
                }
                (positions, read)
            })
            .filter(|(positions, _)| !positions.is_empty())
            .collect()
    }

    /// In a replay: the batches that this tick reads and applies.
    pub(super) fn replayed(&mut self) -> Option<Vec<Vec<ChunkPos>>> {
        let mut script = self.script.take()?;
        script.retain(|p| self.out.remove(p).is_some());
        Some(batches(&script))
    }

    /// Stops waiting for the reads of these positions.
    pub(super) fn forget(&mut self, positions: &[ChunkPos]) {
        for pos in positions {
            self.out.remove(pos);
        }
    }
}

impl Drop for Loads {
    fn drop(&mut self) {
        *self.open.write().unwrap_or_else(PoisonError::into_inner) = false;
    }
}
