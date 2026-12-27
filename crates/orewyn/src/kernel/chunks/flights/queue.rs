//! Which of the handed out steps a chunk thread takes. A generator plugin keeps one copy for
//! each thread, and copies that make chunks beside each other need the same parts of the world:
//! one computes them and the others stand waiting. So a thread takes a step away from where the
//! others work, and close to its own last one, whose parts it still holds
//! ([ADR-0680](../../../../../../docs/adr/ADR-0680-chunk-threads-work-apart.md)).

use std::sync::{Mutex, PoisonError};

use orewyn_shared::world::ChunkPos;

use super::Job;

/// How many chunks apart two threads work, at least, while the queue allows it. A chunk and its
/// decorations read a few chunks around it.
const APART: u32 = 8;

/// The handed out steps that no thread has taken.
#[derive(Default)]
pub(super) struct Queue(Mutex<State>);

#[derive(Default)]
struct State {
    /// In the order in which they were handed out.
    waiting: Vec<Job>,
    /// Where each thread took its last step.
    last: Vec<Option<ChunkPos>>,
}

impl Queue {
    pub(super) fn push(&self, job: Job) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.waiting.push(job);
    }

    /// The next step for thread `thread` of `threads`.
    pub(super) fn take(&self, thread: usize, threads: usize) -> Option<Job> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let State { waiting, last } = &mut *state;
        last.resize(threads.max(thread + 1), None);
        let at = choose(waiting.iter().map(|job| job.pos), last, thread)?;
        let job = waiting.remove(at);
        if let Some(own) = last.get_mut(thread) {
            *own = Some(job.pos);
        }
        Some(job)
    }
}

/// The distance in chunks: the side of the smallest square around one that holds the other.
fn distance(a: ChunkPos, b: ChunkPos) -> u32 {
    a.x.abs_diff(b.x).max(a.z.abs_diff(b.z))
}

/// Which of `waiting` thread `thread` takes, where `last` holds where each thread works. First
/// the one that is least close to another thread, then the one closest to its own last, then the
/// oldest. So no thread stands idle while there is a step.
fn choose(
    waiting: impl Iterator<Item = ChunkPos>,
    last: &[Option<ChunkPos>],
    thread: usize,
) -> Option<usize> {
    let own = last.get(thread).copied().flatten();
    let crowding = |pos: ChunkPos| {
        let others = last.iter().enumerate().filter(|(t, _)| *t != thread);
        others
            .filter_map(|(_, other)| *other)
            .map(|other| APART.saturating_sub(distance(other, pos)))
            .max()
            .unwrap_or(0)
    };
    waiting
        .enumerate()
        .min_by_key(|(_, pos)| (crowding(*pos), own.map_or(0, |own| distance(own, *pos))))
        .map(|(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32) -> ChunkPos {
        ChunkPos { x, z }
    }

    fn chosen(waiting: &[ChunkPos], last: &[Option<ChunkPos>], thread: usize) -> Option<ChunkPos> {
        let index = choose(waiting.iter().copied(), last, thread)?;
        waiting.get(index).copied()
    }

    #[test]
    fn a_thread_takes_a_step_away_from_the_others_and_close_to_its_own() {
        let waiting = [at(1, 0), at(30, 0), at(12, 0)];
        let last = [Some(at(0, 0)), Some(at(13, 1))];
        assert_eq!(chosen(&waiting, &last, 0), Some(at(1, 0)));
        assert_eq!(chosen(&waiting, &last, 1), Some(at(12, 0)));
    }

    #[test]
    fn a_thread_that_has_not_worked_takes_the_oldest_step_away_from_the_others() {
        let waiting = [at(1, 0), at(30, 0), at(20, 0)];
        let last = [Some(at(0, 0)), None];
        assert_eq!(chosen(&waiting, &last, 1), Some(at(30, 0)));
    }

    #[test]
    fn a_thread_takes_the_least_crowded_step_when_all_are_close_to_others() {
        let waiting = [at(1, 0), at(5, 0)];
        let last = [Some(at(0, 0)), None];
        assert_eq!(chosen(&waiting, &last, 1), Some(at(5, 0)));
        assert_eq!(chosen(&[], &last, 1), None);
    }

    /// The slowdown that the queue is there to stop: threads that make chunks beside each other
    /// wait for each other. Threads that all have work over a wide area stay apart.
    #[test]
    fn threads_that_all_have_work_stay_apart() {
        let mut waiting: Vec<ChunkPos> = (0..32)
            .flat_map(|x| (0..16).map(move |z| at(x, z)))
            .collect();
        let mut last = [None; 4];
        for thread in (0..last.len()).cycle().take(64) {
            let index = choose(waiting.iter().copied(), &last, thread).unwrap();
            let pos = waiting.remove(index);
            last[thread] = Some(pos);
            for (other, held) in last.iter().enumerate() {
                let close = held.is_some_and(|p| distance(p, pos) < APART);
                assert!(other == thread || !close, "{thread} {other} {pos:?}");
            }
        }
    }
}
