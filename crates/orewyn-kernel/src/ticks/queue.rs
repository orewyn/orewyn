//! The scheduled ticks of one world and one kind (blocks or fluids), in vanilla's order.
//!
//! Each chunk has its own queue, sorted by due tick, then priority, then the order added. A tick
//! of the world takes the due ticks of the chunks that tick, always the chunk whose first tick
//! has the highest priority and was added first (`LevelTicks`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, ChunkPos};

mod chunk;

use chunk::ChunkQueue;

/// Vanilla's limit on the ticks of one kind that one world runs in one tick.
pub(crate) const MAX_PER_TICK: usize = 65_536;

/// A tick to schedule, or one that is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Due<N = Arc<str>> {
    pub pos: Pos,
    /// The block or fluid that asked for it.
    pub name: N,
}

/// The scheduled ticks of the open chunks of a world.
#[derive(Debug, Default)]
pub(crate) struct TickQueue {
    chunks: BTreeMap<ChunkPos, ChunkQueue>,
    /// The order number of the next tick that is added.
    next: i64,
    /// The chunks whose ticks changed since [`TickQueue::take_changed`].
    changed: BTreeSet<ChunkPos>,
    /// The chunks that have ticks waiting, by when their first one is due, so that a tick
    /// looks at no other.
    first: BTreeSet<(i64, ChunkPos)>,
}

impl TickQueue {
    /// Takes over the ticks of a chunk that reached `full` at `now`. They run before ticks of
    /// the same priority that are added later, in the order that chunk data lists them.
    pub(crate) fn open(&mut self, chunk: ChunkPos, saved: &[SavedTick], now: i64) {
        self.close(chunk);
        let mut queue = ChunkQueue::default();
        let count = i64::try_from(saved.len()).unwrap_or(i64::MAX);
        for (order, tick) in (-count..).zip(saved) {
            let BlockPos { x, y, z } = tick.pos;
            let at = now.saturating_add(i64::from(tick.delay));
            queue.add([x, y, z], &tick.name, (at, tick.priority, order));
        }
        if let Some(at) = queue.first_at() {
            self.first.insert((at, chunk));
        }
        self.chunks.insert(chunk, queue);
    }

    /// Drops the ticks of a chunk that leaves memory.
    pub(crate) fn close(&mut self, chunk: ChunkPos) {
        let queue = self.chunks.remove(&chunk);
        if let Some(at) = queue.and_then(|q| q.first_at()) {
            self.first.remove(&(at, chunk));
        }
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

    /// The ticks of a chunk that wait, in no order: where, when due, the priority and the
    /// order added.
    pub(crate) fn waiting(
        &self,
        chunk: ChunkPos,
    ) -> impl Iterator<Item = (Pos, i64, TickPriority, i64)> {
        let queue = self.chunks.get(&chunk).into_iter();
        queue.flat_map(move |q| q.waiting(chunk))
    }

    /// Whether a chunk has ticks that wait.
    pub(crate) fn waits(&self, chunk: ChunkPos) -> bool {
        self.chunks
            .get(&chunk)
            .is_some_and(|q| q.first_at().is_some())
    }

    /// The ticks of an open chunk as chunk data holds them, in the order that they would run.
    pub(crate) fn saved(&self, chunk: ChunkPos, now: i64) -> Option<Vec<SavedTick>> {
        Some(self.chunks.get(&chunk)?.saved(chunk, now))
    }

    /// Whether a tick for the position and name waits.
    pub(crate) fn has(&self, pos: Pos, name: &str) -> bool {
        let chunk = ChunkPos::of_block(pos[0], pos[2]);
        self.chunks.get(&chunk).is_some_and(|q| q.has(pos, name))
    }

    /// Schedules a tick at `at`. Returns false, and adds nothing, when the chunk is not open or
    /// a tick for the position and name already waits.
    pub(crate) fn schedule<N: AsRef<str>>(
        &mut self,
        due: Due<N>,
        at: i64,
        priority: TickPriority,
    ) -> bool {
        let Due { pos, name } = due;
        let chunk = ChunkPos::of_block(pos[0], pos[2]);
        let Some(queue) = self.chunks.get_mut(&chunk) else {
            return false;
        };
        let before = queue.first_at();
        let added = queue.add(pos, name.as_ref(), (at, priority, self.next));
        if added {
            self.next += 1;
            let after = queue.first_at();
            self.moved(chunk, before, after);
            self.changed.insert(chunk);
        }
        added
    }

    /// Keeps `first` right after the first tick of a chunk may have changed.
    fn moved(&mut self, chunk: ChunkPos, before: Option<i64>, after: Option<i64>) {
        if before == after {
            return;
        }
        if let Some(at) = before {
            self.first.remove(&(at, chunk));
        }
        if let Some(at) = after {
            self.first.insert((at, chunk));
        }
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
        let due = self.first.iter().take_while(|&&(at, _)| at <= now);
        let due: Vec<(i64, ChunkPos)> = due.filter(|(_, c)| active.contains(c)).copied().collect();
        let mut heads: BinaryHeap<Reverse<((TickPriority, i64), ChunkPos)>> = due
            .iter()
            .filter_map(|&(_, c)| Some(Reverse((self.chunks.get(&c)?.head(now)?, c))))
            .collect();
        let mut out = Collected::default();
        while out.due.len() < limit {
            let Some(Reverse((_, chunk))) = heads.pop() else {
                break;
            };
            let Some(queue) = self.chunks.get_mut(&chunk) else {
                continue;
            };
            let Some(taken) = queue.pop(chunk) else {
                continue;
            };
            if let Some(head) = queue.head(now) {
                heads.push(Reverse((head, chunk)));
            }
            out.chunks.insert(chunk);
            out.due.push(taken);
        }
        out.left = !heads.is_empty();
        for (at, chunk) in due {
            let after = self.chunks.get(&chunk).and_then(ChunkQueue::first_at);
            self.moved(chunk, Some(at), after);
        }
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
