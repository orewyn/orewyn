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
    /// Whether all but the first thread take only spare processor time.
    #[cfg(target_os = "linux")]
    spare_time: bool,
}

impl Kind {
    pub(crate) const CHUNKS: Self = Self {
        name: "orewyn-chunks",
        #[cfg(target_os = "linux")]
        nice: CHUNKS_NICE,
        #[cfg(target_os = "linux")]
        spare_time: true,
    };
    pub(crate) const PLUGINS: Self = Self {
        name: "orewyn-plugins",
        #[cfg(target_os = "linux")]
        nice: PLUGINS_NICE,
        #[cfg(target_os = "linux")]
        spare_time: false,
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
                let index = t.index();
                let thread = spawn_thread(&name, move || {
                    stand_back(kind, index);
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

/// Lowers the priority of the calling thread, the `index`th of its set. Linux keeps one for
/// each thread; elsewhere the threads share the cores with the ticks as equals.
///
/// Of the chunk threads, all but the first run only on processor time that nothing else wants
/// (`SCHED_IDLE`). A nice value alone lets them take a large enough part of busy cores to make
/// ticks late. The first one keeps a nice value, so chunks still come on a machine that other
/// work fills ([ADR-3309](../../../../docs/adr/ADR-3309-chunk-threads-take-spare-time.md)).
fn stand_back(kind: Kind, index: usize) {
    #[cfg(target_os = "linux")]
    {
        let lowered = rustix::process::setpriority_process(None, kind.nice)
            .map_err(io::Error::from)
            .and_then(|()| {
                if kind.spare_time && index > 0 {
                    take_spare_time()
                } else {
                    Ok(())
                }
            });
        if let Err(e) = lowered {
            tracing::debug!(
                exception.message = %e,
                "a thread beside the ticks keeps their priority"
            );
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (kind, index);
}

/// Has the calling thread run only when no other thread wants its core.
#[cfg(target_os = "linux")]
fn take_spare_time() -> io::Result<()> {
    use thread_priority::{
        NormalThreadSchedulePolicy, ThreadPriority, ThreadSchedulePolicy,
        set_thread_priority_and_policy, thread_native_id,
    };
    let idle = ThreadSchedulePolicy::Normal(NormalThreadSchedulePolicy::Idle);
    set_thread_priority_and_policy(thread_native_id(), ThreadPriority::Min, idle)
        .map_err(|e| io::Error::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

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
                std::thread::sleep(Duration::from_millis(100));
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

    #[cfg(target_os = "linux")]
    #[test]
    fn all_chunk_threads_but_the_first_take_spare_time_only() {
        use thread_priority::{
            NormalThreadSchedulePolicy, ThreadSchedulePolicy, thread_schedule_policy,
        };
        let beside = Beside::new(2, Kind::CHUNKS).unwrap();
        let (tx, rx) = channel();
        let both = Arc::new(std::sync::Barrier::new(2));
        for _ in 0..2 {
            let (tx, both) = (tx.clone(), Arc::clone(&both));
            beside.run(move || {
                both.wait();
                tx.send(thread_schedule_policy().unwrap()).unwrap();
            });
        }
        drop(tx);
        let idle = ThreadSchedulePolicy::Normal(NormalThreadSchedulePolicy::Idle);
        assert_eq!(rx.iter().filter(|policy| *policy == idle).count(), 1);
    }
}
