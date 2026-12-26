//! Which of the handed out steps a chunk thread takes. A generator plugin keeps one copy for
//! each thread, each with its own memory, and a copy makes a chunk far faster after it made the
//! chunks around it. So a thread prefers the steps of its own tiles.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use orewyn_shared::world::ChunkPos;

use super::Job;

/// A tile is `1 << TILE` chunks wide.
const TILE: u32 = 4;

/// The handed out steps that no thread has taken, in the order in which they were handed out.
#[derive(Default)]
pub(super) struct Queue(Mutex<VecDeque<Job>>);

impl Queue {
    pub(super) fn push(&self, job: Job) {
        let mut queue = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        queue.push_back(job);
    }

    /// The next step for thread `thread` of `threads`.
    pub(super) fn take(&self, thread: usize, threads: usize) -> Option<Job> {
        let mut queue = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = choose(queue.iter().map(|job| job.pos), thread, threads);
        queue.remove(at)
    }
}

/// The first of `waiting` that lies in a tile of `thread`, or else the first of all, so that no
/// thread stands idle.
fn choose(mut waiting: impl Iterator<Item = ChunkPos>, thread: usize, threads: usize) -> usize {
    let threads = i64::try_from(threads.max(1)).unwrap_or(1);
    let own = |pos: ChunkPos| {
        let tile = i64::from(pos.x >> TILE) + 3 * i64::from(pos.z >> TILE);
        usize::try_from(tile.rem_euclid(threads)) == Ok(thread)
    };
    waiting.position(own).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32) -> ChunkPos {
        ChunkPos { x, z }
    }

    #[test]
    fn a_thread_takes_the_first_step_of_its_own_tiles() {
        let waiting = [at(0, 0), at(16, 0), at(17, 3), at(-1, 0)];
        assert_eq!(choose(waiting.into_iter(), 0, 4), 0);
        assert_eq!(choose(waiting.into_iter(), 1, 4), 1);
        assert_eq!(choose(waiting.into_iter(), 3, 4), 3);
    }

    #[test]
    fn a_thread_with_no_step_of_its_own_takes_the_oldest() {
        let waiting = [at(0, 0), at(1, 1)];
        assert_eq!(choose(waiting.into_iter(), 2, 4), 0);
    }

    /// The kind of slowdown that the queue is there to stop: chunks that lie together going to
    /// many copies, each of which then makes what is around them again. However the steps were
    /// handed out, a busy world sends each tile to one thread.
    #[test]
    fn threads_that_all_have_work_never_share_a_tile() {
        let threads = 4;
        let mut waiting: Vec<ChunkPos> = (0..128)
            .flat_map(|x| (0..16).map(move |z| at(x, z)))
            .collect();
        // Nearest first, as the kernel hands them out.
        waiting.sort_by_key(|p| ((p.x - 64).pow(2) + (p.z - 8).pow(2), *p));
        let mut owners = std::collections::BTreeMap::new();
        for thread in (0..threads).cycle().take(waiting.len() / 2) {
            let pos = waiting.remove(choose(waiting.iter().copied(), thread, threads));
            let tile = (pos.x >> TILE, pos.z >> TILE);
            assert_eq!(*owners.entry(tile).or_insert(thread), thread, "{pos:?}");
        }
    }
}
