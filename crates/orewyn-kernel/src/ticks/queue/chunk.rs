//! The ticks that wait in one chunk. A waiting tick is a few numbers: it names its block or
//! fluid by its place in the chunk's list of names.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, ChunkPos};

use super::Due;

/// The most names that the ticks of one chunk have: more than there are blocks and fluids.
/// It bounds what a crafted chunk costs, as each name is searched for in the list.
const MAX_NAMES: usize = 4096;

/// The room that an emptied queue keeps, so that a clock does not allocate each period.
const KEPT: usize = 64;

/// One waiting tick. The fields are in the order that ticks run: when due, the priority, the
/// order added, which no two ticks share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Tick {
    at: i64,
    priority: TickPriority,
    order: i64,
    // The fields of its [`Spot`], not nested: nesting would pad a tick to 32 bytes.
    y: i32,
    name: u16,
    xz: u8,
}

impl Tick {
    fn spot(self) -> Spot {
        let Self { y, name, xz, .. } = self;
        Spot { y, name, xz }
    }
}

/// What a waiting tick is known by: where it is in the chunk, and its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Spot {
    y: i32,
    /// The place in [`ChunkQueue::names`].
    name: u16,
    /// x in the low four bits, z in the high four.
    xz: u8,
}

impl Spot {
    fn new([x, y, z]: Pos, name: u16) -> Self {
        let xz = u8::try_from((x & 15) | (z & 15) << 4).unwrap_or(0);
        Self { y, name, xz }
    }

    fn pos(self, chunk: ChunkPos) -> Pos {
        let x = chunk.x * 16 + i32::from(self.xz & 15);
        let z = chunk.z * 16 + i32::from(self.xz >> 4);
        [x, self.y, z]
    }
}

#[derive(Debug, Default)]
pub(super) struct ChunkQueue {
    ticks: BinaryHeap<Reverse<Tick>>,
    /// One tick waits for each position and name at most.
    waiting: HashSet<Spot>,
    /// The names that ticks of this chunk have had, each once.
    names: Vec<Arc<str>>,
}

impl ChunkQueue {
    fn number(&self, name: &str) -> Option<u16> {
        let at = self.names.iter().position(|n| &**n == name)?;
        u16::try_from(at).ok()
    }

    /// Adds a tick, unless one waits for its position and name. A tick with a name past
    /// [`MAX_NAMES`] is dropped.
    pub(super) fn add(
        &mut self,
        pos: Pos,
        name: &str,
        (at, priority, order): (i64, TickPriority, i64),
    ) -> bool {
        let number = self.number(name).or_else(|| {
            let new = u16::try_from(self.names.len()).ok()?;
            if self.names.len() >= MAX_NAMES {
                return None;
            }
            self.names.push(name.into());
            Some(new)
        });
        let Some(number) = number else {
            return false;
        };
        let spot = Spot::new(pos, number);
        let new = self.waiting.insert(spot);
        if new {
            let Spot { y, name, xz } = spot;
            self.ticks.push(Reverse(Tick {
                at,
                priority,
                order,
                y,
                name,
                xz,
            }));
        }
        new
    }

    pub(super) fn has(&self, pos: Pos, name: &str) -> bool {
        self.number(name)
            .is_some_and(|n| self.waiting.contains(&Spot::new(pos, n)))
    }

    /// When the first tick is due.
    pub(super) fn first_at(&self) -> Option<i64> {
        self.ticks.peek().map(|Reverse(tick)| tick.at)
    }

    /// The order of the first tick among chunks, if it is due at `now`.
    pub(super) fn head(&self, now: i64) -> Option<(TickPriority, i64)> {
        let Reverse(tick) = self.ticks.peek()?;
        (tick.at <= now).then_some((tick.priority, tick.order))
    }

    /// Takes the first tick.
    pub(super) fn pop(&mut self, chunk: ChunkPos) -> Option<Due> {
        let Reverse(tick) = self.ticks.pop()?;
        self.waiting.remove(&tick.spot());
        if self.ticks.is_empty() {
            self.ticks.shrink_to(KEPT);
            self.waiting.shrink_to(KEPT);
        }
        let name = Arc::clone(self.names.get(usize::from(tick.name))?);
        Some(Due {
            pos: tick.spot().pos(chunk),
            name,
        })
    }

    pub(super) fn waiting(
        &self,
        chunk: ChunkPos,
    ) -> impl Iterator<Item = (Pos, i64, TickPriority, i64)> {
        let ticks = self.ticks.iter();
        ticks.map(move |Reverse(t)| (t.spot().pos(chunk), t.at, t.priority, t.order))
    }

    pub(super) fn saved(&self, chunk: ChunkPos, now: i64) -> Vec<SavedTick> {
        let mut ticks: Vec<Tick> = self.ticks.iter().map(|Reverse(t)| *t).collect();
        ticks.sort_unstable();
        let saved = ticks.iter().filter_map(|tick| {
            let [x, y, z] = tick.spot().pos(chunk);
            let delay = tick.at.saturating_sub(now);
            Some(SavedTick {
                pos: BlockPos { x, y, z },
                name: self.names.get(usize::from(tick.name))?.to_string(),
                delay: i32::try_from(delay).unwrap_or(if delay < 0 { i32::MIN } else { i32::MAX }),
                priority: tick.priority,
            })
        });
        saved.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A waiting tick is a few numbers: its entry in the order and its entry among those
    /// that wait take at most 32 bytes, and neither owns anything on the heap.
    #[test]
    fn a_waiting_tick_takes_at_most_32_bytes() {
        fn owns_nothing<T: Copy>() -> usize {
            size_of::<T>()
        }
        assert!(owns_nothing::<Reverse<Tick>>() + owns_nothing::<Spot>() <= 32);
    }
}
