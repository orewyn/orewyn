//! The steps that run beside the ticks. A tick takes in what has finished and hands out what
//! has become ready; it waits for neither
//! ([ADR-0550](../../../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)). Between two
//! ticks [`between`] does the same.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_shared::world::{ChunkPos, Status};

use super::ahead::{AFTER, PAST};
use super::jobs::Job;
use super::world::WorldChunks;
use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::pool::Pool;

mod between;
mod queue;
use queue::Queue;

/// The fewest steps for each thread that are out at a time: one that runs and one that waits.
const LEAST: usize = 2;
/// The most steps for each thread that are out at a time. It bounds what one tick takes in, and
/// what is made for nobody after the players have moved on.
const MOST: usize = 32;

/// One step that is out.
#[derive(Default)]
struct Flight {
    /// A block beside the chunk changed since the step was handed out, so its light is old.
    stale_light: bool,
    /// In a replay: the step itself, which runs in the tick that takes it in.
    kept: Option<Job>,
}

/// The steps of one world that are out, at most one for each chunk.
#[derive(Default)]
pub(super) struct Flights {
    out: BTreeMap<ChunkPos, Flight>,
    /// The handed out steps that wait for a thread.
    queue: Arc<Queue>,
    /// The finished steps. The threads hold it weakly: a world that is gone takes in nothing,
    /// and its queued steps do not run.
    finished: Arc<Mutex<Vec<Job>>>,
    /// How many steps may be out at a time.
    window: usize,
    /// The steps that finished between the last tick and this one.
    finished_between: usize,
    /// In a replay: what the next tick hands out and takes in.
    script: Option<ChunkJobs>,
    /// What the last tick handed out and took in, for the recording.
    pub log: ChunkJobs,
}

impl Flights {
    fn take_finished(&self) -> Vec<Job> {
        let mut finished = self.finished.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *finished)
    }

    /// Room for about two ticks of work: the threads never run dry between two ticks, and the
    /// queue in front of them stays short enough to follow the players.
    fn resize(&mut self, finished: usize, threads: usize) {
        let most = threads.saturating_mul(MOST);
        self.window = (finished * 2).clamp(threads.saturating_mul(LEAST).min(most), most);
    }

    /// Notes that a block beside the chunk at `pos` changed.
    pub(super) fn light_changed(&mut self, pos: ChunkPos) {
        if let Some(flight) = self.out.get_mut(&pos) {
            flight.stale_light = true;
        }
    }
}

fn pair(pos: ChunkPos) -> (i32, i32) {
    (pos.x, pos.z)
}

impl WorldChunks {
    /// Makes the next tick hand out and take in these steps, whatever the threads do.
    pub(crate) fn replay_jobs(&mut self, jobs: ChunkJobs) {
        self.offtick.counted = Some(jobs.written);
        self.loads.follow(jobs.loaded.clone());
        self.away.follow(jobs.packed.clone());
        self.flights.script = Some(jobs);
    }

    /// Takes in the finished steps, then hands out the ready ones, nearest to a player first.
    pub(super) fn advance(&mut self, pool: &Pool) {
        self.flights.log = ChunkJobs::default();
        if let Some(script) = self.flights.script.take() {
            self.follow(pool, script);
        } else if self.settings.beside_ticks {
            let finished = self.flights.take_finished();
            let between = std::mem::take(&mut self.flights.finished_between);
            let done = between + finished.len();
            self.flights.resize(done, pool.beside_threads());
            self.take_in(finished);
            self.hand_out(pool);
        } else {
            self.advance_now(pool, None);
        }
    }

    fn hand_out(&mut self, pool: &Pool) {
        let room = self.flights.window.saturating_sub(self.flights.out.len());
        if room == 0 || self.behind.is_empty() {
            return;
        }
        let threads = pool.beside_threads();
        let ready = self.ready_jobs(room, threads);
        for job in ready {
            self.note_out(job.pos, None);
            self.flights.queue.push(job);
            let queue = Arc::clone(&self.flights.queue);
            let engines = Arc::clone(&self.engines);
            let finished = Arc::downgrade(&self.flights.finished);
            let wake = Arc::clone(pool.wake());
            // One run for each step handed out, so that every step is taken.
            pool.step(move || {
                if finished.strong_count() == 0 {
                    return;
                }
                let thread = rayon::current_thread_index().unwrap_or(0);
                let Some(mut job) = queue.take(thread, threads) else {
                    return;
                };
                job.run(&engines);
                if let Some(finished) = finished.upgrade() {
                    let mut finished = finished.lock().unwrap_or_else(PoisonError::into_inner);
                    finished.push(job);
                    drop(finished);
                    wake.raise();
                }
            });
        }
    }

    /// Up to `room` steps that can run, in the order of the queue. Those of the look ahead
    /// follow only into threads that stand idle.
    fn ready_jobs(&self, room: usize, threads: usize) -> Vec<Job> {
        let from = |place| {
            let first = ChunkPos {
                x: i32::MIN,
                z: i32::MIN,
            };
            (place, first)
        };
        let job = |(_, pos): &(u64, ChunkPos)| {
            let free = !self.flights.out.contains_key(pos);
            free.then(|| self.job(*pos)).flatten()
        };
        let now = self.behind.range(..from(AFTER));
        let now = now.chain(self.behind.range(from(PAST)..));
        let mut ready: Vec<Job> = now.filter_map(job).take(room).collect();
        let idle = threads.saturating_sub(self.flights.out.len() + ready.len());
        let most = idle.min(room.saturating_sub(ready.len()));
        let ahead = self.behind.range(from(AFTER)..from(PAST));
        ready.extend(ahead.filter_map(job).take(most));
        ready
    }

    fn note_out(&mut self, pos: ChunkPos, kept: Option<Job>) {
        self.flights.log.handed_out.push(pair(pos));
        let flight = Flight {
            stale_light: false,
            kept,
        };
        self.flights.out.insert(pos, flight);
    }

    /// Applies finished steps in position order. A step whose chunk changed or left since it was
    /// handed out is dropped, and the chunk is still in the queue.
    fn take_in(&mut self, mut finished: Vec<Job>) {
        finished.sort_by_key(|job| job.pos);
        for job in finished {
            let pos = job.pos;
            self.flights.log.taken_in.push(pair(pos));
            let stale_light = self.flights.out.remove(&pos).is_some_and(|f| f.stale_light);
            if !self.is_current(&job) {
                continue;
            }
            self.apply(job);
            if stale_light && self.full(pos).is_some() {
                self.relight.insert(pos);
            }
        }
    }

    /// A tick of a replay. Each step is handed out in the tick of the recording, so it reads
    /// what it read there, and runs in the tick that took it in.
    fn follow(&mut self, pool: &Pool, script: ChunkJobs) {
        let at = |(x, z)| ChunkPos { x, z };
        let taken = script.taken_in.into_iter().map(at);
        let mut finished: Vec<Job> = taken
            .filter_map(|pos| self.flights.out.get_mut(&pos)?.kept.take())
            .collect();
        pool.map(&mut finished, |job| job.run(&self.engines));
        self.take_in(finished);
        for pos in script.handed_out.into_iter().map(at) {
            if let Some(job) = self.job(pos) {
                self.note_out(pos, Some(job));
            }
        }
    }

    /// Runs steps in this tick and waits for them: one for each chunk that is ready, or, with
    /// `only`, for each of those that is below the status there. Every step reads the chunks as
    /// they were before. Returns whether there was one.
    pub(super) fn advance_now(
        &mut self,
        pool: &Pool,
        only: Option<&BTreeMap<ChunkPos, Status>>,
    ) -> bool {
        let wanted = |pos: &ChunkPos| {
            only.is_none_or(|only| {
                let status = self.get(*pos).map(|c| c.status);
                only.get(pos).is_some_and(|to| status < Some(*to))
            })
        };
        let waiting = self.behind.iter().map(|(_, pos)| *pos);
        let mut ready: Vec<Job> = waiting
            .filter(wanted)
            .filter_map(|pos| self.job(pos))
            .collect();
        pool.map(&mut ready, |job| job.run(&self.engines));
        ready.sort_by_key(|job| job.pos);
        let any = !ready.is_empty();
        for job in ready {
            self.apply(job);
        }
        any
    }
}
