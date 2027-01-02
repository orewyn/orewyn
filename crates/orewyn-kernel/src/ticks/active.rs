//! The chunks whose blocks tick. Each chunk has a count of the viewers and tickets that keep
//! it ticking, so a viewer that goes to another chunk changes only the chunks that enter and
//! leave.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::{WorldChunks, square};
use crate::model::tickets::TicketKind;

/// The chunks that tick: those within the simulation distance of a viewer, and those that a
/// ticket keeps ticking.
#[derive(Debug, Clone, Default)]
pub struct Active {
    /// Those that run scheduled ticks.
    pub blocks: Arc<BTreeSet<ChunkPos>>,
    /// Those that get random ticks. The outer ring of a ticket gets none.
    pub random: Arc<BTreeSet<ChunkPos>>,
}

/// A set of chunks, and how often each one was added to it.
#[derive(Debug, Default)]
struct Counted {
    count: BTreeMap<ChunkPos, u32>,
    /// The chunks that have a count. It is copied only while a tick still holds it.
    set: Arc<BTreeSet<ChunkPos>>,
}

impl Counted {
    fn add(&mut self, chunk: ChunkPos) {
        let count = self.count.entry(chunk).or_default();
        *count += 1;
        if *count == 1 {
            Arc::make_mut(&mut self.set).insert(chunk);
        }
    }

    fn remove(&mut self, chunk: ChunkPos) {
        let Some(count) = self.count.get_mut(&chunk) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            self.count.remove(&chunk);
            Arc::make_mut(&mut self.set).remove(&chunk);
        }
    }
}

/// The active chunks of a world, and what they follow from.
#[derive(Debug, Default)]
pub(super) struct KeptActive {
    blocks: Counted,
    random: Counted,
    /// The chunks that viewers stand in, sorted, one for each viewer.
    viewers: Vec<ChunkPos>,
    distance: i32,
    tickets: Vec<(ChunkPos, TicketKind)>,
}

impl KeptActive {
    fn active(&self) -> Active {
        Active {
            blocks: Arc::clone(&self.blocks.set),
            random: Arc::clone(&self.random.set),
        }
    }

    /// Counts the squares of the viewers that came and went since the last call.
    fn move_viewers(&mut self, viewers: Vec<ChunkPos>) {
        let (mut left, came) = changes(&self.viewers, &viewers);
        let distance = self.distance;
        let reach = distance.unsigned_abs();
        let within =
            |c: ChunkPos, at: ChunkPos| c.x.abs_diff(at.x) <= reach && c.z.abs_diff(at.z) <= reach;
        let square_of = |at: ChunkPos| {
            let side = move |c: i32| c.saturating_sub(distance)..=c.saturating_add(distance);
            side(at.x).flat_map(move |x| side(at.z).map(move |z| ChunkPos { x, z }))
        };
        for new in came {
            // The viewer that left from the nearest chunk: most often the same one, and the
            // two squares then share all but a strip.
            let apart = |old: &ChunkPos| old.x.abs_diff(new.x).max(old.z.abs_diff(new.z));
            let nearest = (0..left.len()).min_by_key(|&i| left.get(i).map(apart));
            let old = nearest.map(|i| left.swap_remove(i));
            for c in square_of(new).filter(|&c| !old.is_some_and(|o| within(c, o))) {
                self.blocks.add(c);
                self.random.add(c);
            }
            if let Some(old) = old {
                for c in square_of(old).filter(|&c| !within(c, new)) {
                    self.blocks.remove(c);
                    self.random.remove(c);
                }
            }
        }
        for c in left.into_iter().flat_map(square_of) {
            self.blocks.remove(c);
            self.random.remove(c);
        }
        self.viewers = viewers;
    }

    /// Counts the squares of the tickets that came and went since the last call.
    fn move_tickets(&mut self, tickets: Vec<(ChunkPos, TicketKind)>) {
        let (left, came) = changes(&self.tickets, &tickets);
        for (chunk, kind) in came {
            square(chunk, kind.block_radius().into()).for_each(|c| self.blocks.add(c));
            square(chunk, kind.random_radius().into()).for_each(|c| self.random.add(c));
        }
        for (chunk, kind) in left {
            square(chunk, kind.block_radius().into()).for_each(|c| self.blocks.remove(c));
            square(chunk, kind.random_radius().into()).for_each(|c| self.random.remove(c));
        }
        self.tickets = tickets;
    }
}

/// What is only in `old` and what is only in `new`, both sorted. A value that is there more
/// often on one side counts that often.
fn changes<T: Ord + Copy>(old: &[T], new: &[T]) -> (Vec<T>, Vec<T>) {
    let (mut left, mut came) = (Vec::new(), Vec::new());
    let (mut old, mut new) = (old.iter().peekable(), new.iter().peekable());
    loop {
        match (old.peek(), new.peek()) {
            (Some(o), Some(n)) if o == n => {
                old.next();
                new.next();
            }
            (Some(o), n) if n.is_none_or(|n| o < n) => left.extend(old.next().copied()),
            (_, Some(_)) => came.extend(new.next().copied()),
            _ => return (left, came),
        }
    }
}

impl WorldChunks {
    /// The chunks that tick for viewers that stand in the chunks `viewers`.
    pub fn active(&mut self, mut viewers: Vec<ChunkPos>, distance: i32) -> Active {
        viewers.sort_unstable();
        let kept = &mut self.ticks.active;
        if kept.distance != distance {
            *kept = KeptActive {
                distance,
                ..KeptActive::default()
            };
        }
        if kept.viewers != viewers {
            kept.move_viewers(viewers);
        }
        if !self.kept.held().eq(kept.tickets.iter().copied()) {
            kept.move_tickets(self.kept.held().collect());
        }
        kept.active()
    }
}
