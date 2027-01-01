//! The work-stealing pool, and the one place where the kernel and the host
//! start threads ([ADR-0057](../../../../docs/adr/ADR-0057-the-pool-crate.md)).
//!
//! `workers = 1` has no pool: [`Pool::map`] is a loop on the calling thread
//! ([ADR-0058](../../../../docs/adr/ADR-0058-the-single-worker-path.md)). In both
//! paths the results come back in the order of the units, so the worker
//! count changes the time of a phase and never its result. The threads of the plugins are
//! apart from the workers.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::io;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use rayon::prelude::*;

mod pace;
mod plugins;
mod throttle;
mod wake;

pub use pace::Pace;

use super::beside::{Beside, Kind};

/// Starts a named thread. Every thread of the kernel and the host starts
/// here, so clippy's `disallowed-methods` can reject `std::thread::spawn`
/// everywhere else. Plugins start no threads: the host runs them on the threads of the pool.
///
/// # Errors
///
/// The operating system could not start the thread.
#[allow(
    clippy::disallowed_methods,
    reason = "the one place that starts threads"
)]
pub fn spawn_thread<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<JoinHandle<T>> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// The pool of a kernel: none for one worker.
pub struct Pool {
    in_tick: Option<rayon::ThreadPool>,
    workers: usize,
    /// The threads beside the ticks: as many as the workers, or this many.
    beside_threads: Option<usize>,
    /// The threads of the plugins, from the first call on; `None` when they did not start.
    plugins: OnceLock<Option<Arc<Beside>>>,
    /// As many as the cores, or this many.
    plugin_threads: Option<usize>,
    /// Every paced phase goes to the workers ([`Pool::sharing_small`]).
    share_small: bool,
    /// Those threads, from the first work for them on; `None` when they did not start.
    beside: OnceLock<Option<Beside>>,
    /// How many steps run there at once, from the first step or tick on.
    throttle: OnceLock<Arc<throttle::Throttle>>,
    wake: OnceLock<Arc<wake::Wake>>,
}

impl Pool {
    /// A pool for `workers` threads: 0 is the number of available cores and
    /// 1 builds no pool.
    ///
    /// # Errors
    ///
    /// A thread of the pool could not start.
    pub fn new(workers: usize) -> io::Result<Self> {
        let workers = if workers == 0 { cores() } else { workers };
        if workers <= 1 {
            return Ok(Self::single());
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .thread_name(|i| format!("orewyn-worker-{i}"))
            .spawn_handler(|t| {
                let name = t.name().unwrap_or("orewyn-worker").to_owned();
                spawn_thread(&name, move || t.run()).map(|_| ())
            })
            .build()
            .map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            in_tick: Some(pool),
            workers,
            beside_threads: None,
            share_small: false,
            beside: OnceLock::new(),
            plugins: OnceLock::new(),
            plugin_threads: None,
            throttle: OnceLock::new(),
            wake: OnceLock::new(),
        })
    }

    /// No pool: everything runs on the calling thread.
    #[must_use]
    pub const fn single() -> Self {
        Self {
            in_tick: None,
            workers: 1,
            beside_threads: None,
            share_small: false,
            beside: OnceLock::new(),
            plugins: OnceLock::new(),
            plugin_threads: None,
            throttle: OnceLock::new(),
            wake: OnceLock::new(),
        }
    }

    /// Sets the number of threads that work beside the ticks; 0 is as many as the workers.
    #[must_use]
    pub fn with_beside(mut self, threads: usize) -> Self {
        self.beside_threads = (threads > 0).then_some(threads);
        self
    }

    /// With `yes`, [`Pool::map_paced`] hands every phase to the workers, however small, and
    /// pauses in each unit so that they finish out of order. For tests.
    #[must_use]
    pub const fn sharing_small(mut self, yes: bool) -> Self {
        self.share_small = yes;
        self
    }

    /// The number of threads that work beside the ticks.
    #[must_use]
    pub fn beside_threads(&self) -> usize {
        self.beside_threads.unwrap_or(self.workers)
    }

    /// Runs `work` on a thread beside the ticks, after what was queued there before it, and
    /// returns at once. If those threads cannot start it runs here. `work` must not panic.
    pub(crate) fn beside(&self, work: impl FnOnce() + Send + 'static) {
        let started = self.beside.get_or_init(|| {
            Beside::new(self.beside_threads(), Kind::CHUNKS)
                .inspect_err(|e| {
                    tracing::error!(
                        exception.message = %e,
                        "the chunk threads did not start; ticks make the chunks"
                    );
                })
                .ok()
        });
        match started {
            Some(beside) => beside.run(work),
            None => work(),
        }
    }

    /// Ends the threads beside the ticks: what is queued is left out, what runs is waited for.
    pub(crate) fn stop_beside(&mut self) {
        self.drop_held_steps();
        drop(self.beside.take());
    }

    /// The number of workers in use.
    #[must_use]
    pub const fn workers(&self) -> usize {
        self.workers
    }

    /// Runs `f` on each unit and returns the results in the order of the
    /// units, on the pool or on this thread.
    pub fn map<T, R>(&self, units: &mut [T], f: impl Fn(&mut T) -> R + Sync + Send) -> Vec<R>
    where
        T: Send,
        R: Send,
    {
        match &self.in_tick {
            Some(pool) if units.len() > 1 => pool.install(|| units.par_iter_mut().map(f).collect()),
            _ => units.iter_mut().map(f).collect(),
        }
    }

    /// [`Pool::map`] for a phase that runs many times each second: it stays on
    /// this thread while `pace` says that the work is too small to share.
    pub fn map_paced<T, R>(
        &self,
        pace: &mut Pace,
        units: &mut [T],
        f: impl Fn(&mut T) -> R + Sync + Send,
    ) -> Vec<R>
    where
        T: Send,
        R: Send,
    {
        let shared = AtomicU64::new(0);
        let timed = |unit: &mut T| {
            if self.share_small {
                pace::stagger(&shared);
            }
            let start = SystemClock.now();
            let result = f(unit);
            (SystemClock.since(start), result)
        };
        let done: Vec<(Duration, R)> = if self.share_small || pace.worth_sharing(units.len()) {
            self.map(units, timed)
        } else {
            units.iter_mut().map(timed).collect()
        };
        if !done.is_empty() {
            pace.learn(done.iter().map(|(took, _)| *took).sum(), done.len());
        }
        done.into_iter().map(|(_, result)| result).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_phases_stay_here_and_large_ones_are_shared() {
        let mut pace = Pace::default();
        assert!(!pace.worth_sharing(64));
        pace.learn(Duration::from_millis(64), 64);
        assert!(pace.worth_sharing(64));
        pace.learn(Duration::ZERO, 64);
        assert!(pace.worth_sharing(64), "one cheap phase changes little");
        for _ in 0..64 {
            pace.learn(Duration::ZERO, 64);
        }
        assert!(!pace.worth_sharing(64));
    }

    #[test]
    fn results_keep_the_order_of_the_units() {
        let pool = Pool::new(4).unwrap();
        let mut pace = Pace::default();
        for unit in [Duration::ZERO, Duration::from_secs(1)] {
            pace.unit = unit;
            let got = pool.map_paced(&mut pace, &mut [3, 1, 2], |n| *n * 10);
            assert_eq!(got, [30, 10, 20]);
        }
    }
}
