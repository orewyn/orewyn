//! Threads that stand back for the tick: those that generate and light chunks, which no tick
//! waits for ([ADR-0550](../../../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)),
//! and those that run plugins ([ADR-0790](../../../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use super::pool::spawn_thread;

/// How far the threads stand back for every other thread of the process, as a Unix nice value.
/// A tick that wakes up gets a core at once, however many chunks are being made.
#[cfg(target_os = "linux")]
const CHUNKS_NICE: i32 = 10;

/// The same for the threads of the plugins: less far, because a tick waits for some of their
/// calls.
#[cfg(target_os = "linux")]
const PLUGINS_NICE: i32 = 5;

/// What a set of threads is called and how far it stands back.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Kind {
    name: &'static str,
    #[cfg(target_os = "linux")]
    nice: i32,
}

impl Kind {
    pub(crate) const CHUNKS: Self = Self {
        name: "orewyn-chunks",
        #[cfg(target_os = "linux")]
        nice: CHUNKS_NICE,
    };
    pub(crate) const PLUGINS: Self = Self {
        name: "orewyn-plugins",
        #[cfg(target_os = "linux")]
        nice: PLUGINS_NICE,
    };
}

/// Threads with a queue of their own. Dropping them leaves out what is queued and waits for
/// what runs.
pub(crate) struct Beside {
    /// `None` only while it is dropped.
    pool: Option<rayon::ThreadPool>,
    threads: Vec<JoinHandle<()>>,
    stopping: Arc<AtomicBool>,
}

impl Beside {
    /// Starts `threads` threads.
    ///
    /// # Errors
    ///
    /// The operating system could not start a thread.
    pub(crate) fn new(threads: usize, kind: Kind) -> io::Result<Self> {
        let started = Mutex::new(Vec::with_capacity(threads));
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(move |i| format!("{}-{i}", kind.name))
            .spawn_handler(|t| {
                let name = t.name().unwrap_or(kind.name).to_owned();
                let thread = spawn_thread(&name, move || {
                    stand_back(kind);
                    t.run();
                })?;
                started
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(thread);
                Ok(())
            })
            .build()
            .map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Self {
            pool: Some(pool),
            threads: started.into_inner().unwrap_or_else(PoisonError::into_inner),
            stopping: Arc::default(),
        })
    }

    /// Runs `work` on one of the threads, after what was queued before it. `work` must not
    /// panic: that would end the process.
    pub(crate) fn run(&self, work: impl FnOnce() + Send + 'static) {
        let stopping = Arc::clone(&self.stopping);
        if let Some(pool) = &self.pool {
            pool.spawn_fifo(move || {
                if !stopping.load(Ordering::Relaxed) {
                    work();
                }
            });
        }
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        drop(self.pool.take());
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// Lowers the priority of the calling thread. Linux keeps one for each thread; elsewhere the
/// threads share the cores with the ticks as equals.
fn stand_back(kind: Kind) {
    #[cfg(target_os = "linux")]
    if let Err(e) = rustix::process::setpriority_process(None, kind.nice) {
        tracing::debug!(
            exception.message = %e,
            "a thread beside the ticks keeps their priority"
        );
    }
    #[cfg(not(target_os = "linux"))]
    let _ = kind;
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;
    use orewyn_model::clock::sleep_blocking;

    #[test]
    fn work_runs_in_the_order_that_it_was_queued_in() {
        let beside = Beside::new(1, Kind::CHUNKS).unwrap();
        let (tx, rx) = channel();
        for n in 0..8 {
            let tx = tx.clone();
            beside.run(move || tx.send(n).unwrap());
        }
        drop(tx);
        assert_eq!(rx.iter().collect::<Vec<_>>(), (0..8).collect::<Vec<_>>());
    }

    #[test]
    fn dropping_waits_for_what_runs_and_leaves_out_the_rest() {
        let beside = Beside::new(1, Kind::CHUNKS).unwrap();
        let (tx, rx) = channel();
        let (started, running) = channel();
        for n in 0..3 {
            let (tx, started) = (tx.clone(), started.clone());
            beside.run(move || {
                let _ = started.send(());
                sleep_blocking(Duration::from_millis(100));
                let _ = tx.send(n);
            });
        }
        drop(tx);
        running.recv().unwrap();
        drop(beside);
        assert_eq!(rx.iter().collect::<Vec<i32>>(), [0]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_the_threads_beside_the_ticks_stand_back() {
        let nice = || rustix::process::getpriority_process(None).unwrap();
        let before = nice();
        let beside = Beside::new(1, Kind::CHUNKS).unwrap();
        let (tx, rx) = channel();
        beside.run(move || tx.send(nice()).unwrap());
        assert_eq!(rx.recv().unwrap(), before.max(CHUNKS_NICE));
        assert_eq!(nice(), before);
    }
}
