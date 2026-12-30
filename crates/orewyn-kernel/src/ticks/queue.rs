//! The scheduled ticks of one world and one kind (blocks or fluids), in vanilla's order.
//!
//! Each chunk has its own queue, sorted by due tick, then priority, then the order added. A tick
//! of the world takes the due ticks of the chunks that tick, always the chunk whose first tick
//! has the highest priority and was added first (`LevelTicks`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, ChunkPos};

/// Vanilla's limit on the ticks of one kind that one world runs in one tick.
pub(crate) const MAX_PER_TICK: usize = 65_536;

/// When a tick is due, its priority, and the order added.
type Key = (i64, TickPriority, i64);

/// A tick that is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Due {
    pub pos: Pos,
    /// The block or fluid that asked for it.
    pub name: String,
}

#[derive(Debug, Default)]
struct ChunkQueue {
    ticks: BTreeMap<Key, Due>,
    /// One tick waits for each position and name at most.
    waiting: BTreeSet<(Pos, String)>,
}

impl ChunkQueue {
    fn add(&mut self, key: Key, due: Due) -> bool {
        let new = self.waiting.insert((due.pos, due.name.clone()));
        if new {
            self.ticks.insert(key, due);
        }
        new
    }

    /// The order of the first tick among chunks, if it is due at `now`.
    fn head(&self, now: i64) -> Option<(TickPriority, i64)> {
        let (&(at, priority, order), _) = self.ticks.first_key_value()?;
        (at <= now).then_some((priority, order))
    }
}

/// The scheduled ticks of the open chunks of a world.
#[derive(Debug, Default)]
pub(crate) struct TickQueue {
    chunks: BTreeMap<ChunkPos, ChunkQueue>,
    /// The order number of the next tick that is added.
    next: i64,
    /// The chunks whose ticks changed since [`TickQueue::take_changed`].
    changed: BTreeSet<ChunkPos>,
    /// The chunks that have ticks waiting, so that a tick looks at no other.
    busy: BTreeSet<ChunkPos>,
}

impl TickQueue {
    /// Takes over the ticks of a chunk that reached `full` at `now`. They run before ticks of
    /// the same priority that are added later, in the order that chunk data lists them.
    pub(crate) fn open(&mut self, chunk: ChunkPos, saved: &[SavedTick], now: i64) {
        let mut queue = ChunkQueue::default();
        let count = i64::try_from(saved.len()).unwrap_or(i64::MAX);
        for (order, tick) in (-count..).zip(saved) {
            let BlockPos { x, y, z } = tick.pos;
            let due = Due {
                pos: [x, y, z],
                name: tick.name.clone(),
            };
            let at = now.saturating_add(i64::from(tick.delay));
            queue.add((at, tick.priority, order), due);
        }
        if queue.ticks.is_empty() {
            self.busy.remove(&chunk);
        } else {
            self.busy.insert(chunk);
        }
        self.chunks.insert(chunk, queue);
        self.changed.insert(chunk);
    }

    /// Drops the ticks of a chunk that leaves memory.
    pub(crate) fn close(&mut self, chunk: ChunkPos) {
        self.chunks.remove(&chunk);
        self.busy.remove(&chunk);
        self.changed.insert(chunk);
    }

    /// The chunks whose ticks changed since the last call.
    pub(crate) fn take_changed(&mut self) -> BTreeSet<ChunkPos> {
        std::mem::take(&mut self.changed)
    }

    /// The open chunks.
    pub(crate) fn open_chunks(&self) -> impl Iterator<Item = ChunkPos> {
        self.chunks.keys().copied()
    }

    /// The ticks of a chunk that wait: where, when due, the priority and the order added.
    pub(crate) fn waiting(
        &self,
        chunk: ChunkPos,
    ) -> impl Iterator<Item = (Pos, i64, TickPriority, i64)> {
        let queue = self.chunks.get(&chunk).into_iter();
        queue.flat_map(|q| {
            q.ticks
                .iter()
                .map(|(&(at, priority, order), due)| (due.pos, at, priority, order))
        })
    }

    /// Whether a chunk has ticks that wait.
    pub(crate) fn waits(&self, chunk: ChunkPos) -> bool {
        self.chunks.get(&chunk).is_some_and(|q| !q.ticks.is_empty())
    }

    /// The ticks of an open chunk as chunk data holds them, in the order that they would run.
    pub(crate) fn saved(&self, chunk: ChunkPos, now: i64) -> Option<Vec<SavedTick>> {
        let queue = self.chunks.get(&chunk)?;
        let saved = queue.ticks.iter().map(|(&(at, priority, _), due)| {
            let [x, y, z] = due.pos;
            let delay = at.saturating_sub(now);
            SavedTick {
                pos: BlockPos { x, y, z },
                name: due.name.clone(),
                delay: i32::try_from(delay).unwrap_or(if delay < 0 { i32::MIN } else { i32::MAX }),
                priority,
            }
        });
        Some(saved.collect())
    }

    /// Whether a tick for the position and name waits.
    pub(crate) fn has(&self, pos: Pos, name: &str) -> bool {
        let chunk = ChunkPos::of_block(pos[0], pos[2]);
        self.chunks
            .get(&chunk)
            .is_some_and(|q| q.waiting.contains(&(pos, name.to_owned())))
    }

    /// Schedules a tick at `at`. Returns false, and adds nothing, when the chunk is not open or
    /// a tick for the position and name already waits.
    pub(crate) fn schedule(&mut self, due: Due, at: i64, priority: TickPriority) -> bool {
        let chunk = ChunkPos::of_block(due.pos[0], due.pos[2]);
        let Some(queue) = self.chunks.get_mut(&chunk) else {
            return false;
        };
        let added = queue.add((at, priority, self.next), due);
        self.next += i64::from(added);
        if added {
            self.changed.insert(chunk);
            self.busy.insert(chunk);
        }
        added
    }

    /// Takes the ticks of the `active` chunks that are due at `now`, at most `limit`, in the
    /// order to run them. Returns with them the chunks that lost ticks, and whether due ticks
    /// are left for the next tick.
    pub(crate) fn collect(
        &mut self,
        now: i64,
        limit: usize,
        active: &BTreeSet<ChunkPos>,
    ) -> Collected {
        let mut heads: BinaryHeap<Reverse<((TickPriority, i64), ChunkPos)>> = self
            .busy
            .iter()
            .filter(|c| active.contains(c))
            .filter_map(|&c| Some(Reverse((self.chunks.get(&c)?.head(now)?, c))))
            .collect();
        let mut out = Collected::default();
        while out.due.len() < limit {
            let Some(Reverse((_, chunk))) = heads.pop() else {
                break;
            };
            let Some(queue) = self.chunks.get_mut(&chunk) else {
                continue;
            };
            let Some((_, due)) = queue.ticks.pop_first() else {
                continue;
            };
            queue.waiting.remove(&(due.pos, due.name.clone()));
            if queue.ticks.is_empty() {
                self.busy.remove(&chunk);
            }
            if let Some(head) = queue.head(now) {
                heads.push(Reverse((head, chunk)));
            }
            out.chunks.insert(chunk);
            out.due.push(due);
        }
        out.left = !heads.is_empty();
        self.changed.extend(&out.chunks);
        out
    }
}

/// What [`TickQueue::collect`] took.
#[derive(Debug, Default)]
pub(crate) struct Collected {
    pub due: Vec<Due>,
    pub chunks: BTreeSet<ChunkPos>,
    pub left: bool,
}

#[cfg(test)]
mod tests;
