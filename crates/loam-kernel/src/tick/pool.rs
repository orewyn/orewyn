//! The work-stealing pool, and the one place where the kernel and the host
//! start threads ([ADR 0066](../../../../docs/adr/0066-the-pool-crate.md)).
//!
//! `workers = 1` has no pool: [`Pool::map`] is a loop on the calling thread
//! ([ADR 0067](../../../../docs/adr/0067-the-single-worker-path.md)). In both
//! paths the results come back in the order of the units, so the worker
//! count changes the time of a phase and never its result.

use std::io;
use std::thread::JoinHandle;

use rayon::prelude::*;

/// Starts a named thread. Every thread of the kernel and the host starts
/// here, so clippy's `disallowed-methods` can reject `std::thread::spawn`
/// everywhere else. Plugins start no threads.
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

/// The pool of a kernel: none for one worker.
pub struct Pool {
    pool: Option<rayon::ThreadPool>,
    workers: usize,
}

impl Pool {
    /// A pool for `workers` threads: 0 is the number of available cores and
    /// 1 builds no pool.
    ///
    /// # Errors
    ///
    /// A thread of the pool could not start.
    pub fn new(workers: usize) -> io::Result<Self> {
        let workers = if workers == 0 {
            std::thread::available_parallelism().map_or(1, usize::from)
        } else {
            workers
        };
        if workers <= 1 {
            return Ok(Self {
                pool: None,
                workers: 1,
            });
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .thread_name(|i| format!("loam-worker-{i}"))
            .spawn_handler(|t| {
                let name = t.name().unwrap_or("loam-worker").to_owned();
                spawn_thread(&name, move || t.run()).map(|_| ())
            })
            .build()
            .map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            pool: Some(pool),
            workers,
        })
    }

    /// No pool: everything runs on the calling thread.
    #[must_use]
    pub const fn single() -> Self {
        Self {
            pool: None,
            workers: 1,
        }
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
        match &self.pool {
            None => units.iter_mut().map(f).collect(),
            Some(pool) => pool.install(|| units.par_iter_mut().map(f).collect()),
        }
    }
}
