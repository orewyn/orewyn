//! Which steps are handed out, and in what order. Those of the look ahead come last and go only
//! to threads that stand idle, but one that a wanted step waits for is a wanted step itself
//! ([ADR-3713](../../../../../docs/adr/ADR-3713-chunks-ahead-of-moving-players-are-margins.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::{ChunkPos, Status};

use crate::kernel::chunks::ahead::{AFTER, PAST};
use crate::kernel::chunks::jobs::{Action, Job};
use crate::kernel::chunks::world::WorldChunks;
use crate::kernel::chunks::writes::square;

fn from(place: u64) -> (u64, ChunkPos) {
    let first = ChunkPos {
        x: i32::MIN,
        z: i32::MIN,
    };
    (place, first)
}

impl WorldChunks {
    /// Up to `room` steps that can run, in the order of the queue, then those of the look ahead
    /// for the threads of `threads` that stand idle.
    pub(in super::super) fn ready_jobs(&self, room: usize, threads: usize) -> Vec<Job> {
        let job = |pos: ChunkPos| {
            let free = !self.flights.out.contains_key(&pos);
            free.then(|| self.job(pos)).flatten()
        };
        let now = self.behind.range(..from(AFTER));
        let now = now.chain(self.behind.range(from(PAST)..));
        let mut ready: Vec<Job> = now.filter_map(|(_, pos)| job(*pos)).take(room).collect();
        let ahead = self.behind.range(from(AFTER)..from(PAST));
        let mut ahead: Vec<ChunkPos> = ahead.map(|(_, pos)| *pos).collect();
        if ahead.is_empty() {
            return ready;
        }
        let urgent = self.urgent(&ahead);
        let more = ahead.iter().filter(|pos| urgent.contains(pos));
        let most = room.saturating_sub(ready.len());
        ready.extend(more.filter_map(|pos| job(*pos)).take(most));
        ahead.retain(|pos| !urgent.contains(pos));
        let idle = threads.saturating_sub(self.flights.out.len() + ready.len());
        let most = idle.min(room.saturating_sub(ready.len()));
        ready.extend(ahead.into_iter().filter_map(job).take(most));
        ready
    }

    /// The chunks of `ahead`, those that only the look ahead wants, that a wanted step waits
    /// for, directly or through others.
    // ponytail: every chunk ahead looks around itself at each hand out. Upgrade path: keep what
    // waits for what, and change it when a request or a step does.
    fn urgent(&self, ahead: &[ChunkPos]) -> BTreeSet<ChunkPos> {
        let plan = self.pipeline.plan.iter().flat_map(|p| p.steps().iter());
        let widest = i32::from(plan.map(|s| s.radius).max().unwrap_or(0).max(1));
        let mut urgent = BTreeSet::new();
        loop {
            let found = urgent.len();
            for &pos in ahead {
                let waited_for = !urgent.contains(&pos)
                    && square(pos, 2 * widest).any(|other| {
                        let wanted = self.entries.get(&other).and_then(|e| e.queued);
                        let wanted = wanted.is_some_and(|q| !(AFTER..PAST).contains(&q));
                        (wanted || urgent.contains(&other)) && self.waits_for(other, pos)
                    });
                if waited_for {
                    urgent.insert(pos);
                }
            }
            if urgent.len() == found {
                return urgent;
            }
        }
    }

    /// Whether a step of the chunk at `later` can have to wait for one of the chunk at `first`:
    /// it reads it at a status that it lacks, or writes after it where their writes overlap, or
    /// takes the writing step in one tile with it.
    fn waits_for(&self, later: ChunkPos, first: ChunkPos) -> bool {
        if later == first {
            return false;
        }
        let apart = later.x.abs_diff(first.x).max(later.z.abs_diff(first.z));
        let status = |pos| {
            let chunk = self.entries.get(&pos).and_then(|e| e.chunk.as_ref());
            chunk.map_or(Status::Empty, |c| c.status)
        };
        let action = self.action(status(later));
        let (radius, needs) = self.reads(action);
        // A tile reads around each of its chunks, which are next to its first.
        let tile = u32::from(matches!(action, Action::Step(step) if step.writes));
        if status(first) < needs && apart <= u32::from(radius) + tile {
            return true;
        }
        let Some(step) = self.writing() else {
            return false;
        };
        let place = |pos| self.untaken(pos, step).and_then(|e| e.place);
        match (place(first), place(later)) {
            (Some(a), Some(b)) if a == b => apart <= 1,
            (Some(a), Some(b)) => a < b && apart <= 2 * u32::from(step.radius),
            _ => false,
        }
    }
}
