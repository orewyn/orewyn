//! Runs jobs that wait for one another, several at a time, and hands over their results in
//! the order of the jobs.

use std::collections::BTreeSet;
use std::sync::mpsc::{Sender, channel};

use rayon::{Scope, ThreadPoolBuilder};
use tracing::dispatcher;

/// One job.
pub(super) enum Work<'a, T> {
    /// It runs on the caller's thread.
    Here(Box<dyn FnOnce() -> T + 'a>),
    /// It runs on a thread of its own.
    Apart(Box<dyn FnOnce() -> T + Send + 'a>),
}

/// Sends the result of a job when dropped, so that a thread that panics is heard of too.
struct Back<T> {
    to: Sender<(usize, Option<T>)>,
    job: usize,
    result: Option<T>,
}

impl<T> Drop for Back<T> {
    fn drop(&mut self) {
        // The receiver lives until every job is heard of.
        let _ = self.to.send((self.job, self.result.take()));
    }
}

/// Runs one job for each entry of `waits`, which names the earlier jobs that end before it
/// starts, at most `threads` at a time. `done` gets each result in the order of the jobs, as
/// soon as it and all before it are there; `None` is a job whose thread stopped.
pub(super) fn run<'a, T: Send + 'a>(
    waits: &[BTreeSet<usize>],
    threads: usize,
    mut work: impl FnMut(usize) -> Work<'a, T>,
    mut done: impl FnMut(usize, Option<T>),
) {
    let log = dispatcher::get_default(Clone::clone);
    let (to, results) = channel();
    let mut waiting: BTreeSet<usize> = (0..waits.len()).collect();
    let mut ended: Vec<Option<Option<T>>> = waits.iter().map(|_| None).collect();
    let mut finished = BTreeSet::new();
    let (mut running, mut next) = (0_usize, 0);
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .thread_name(|i| format!("orewyn-start-{i}"))
        .build();
    // Without a pool, every job runs on the caller's thread.
    let pool = pool.ok();
    let mut caller = |scope: Option<&Scope<'a>>| {
        while next < waits.len() {
            let ready: Vec<usize> = waiting
                .iter()
                .copied()
                .filter(|&i| waits.get(i).is_some_and(|w| w.is_subset(&finished)))
                .take(threads.max(1).saturating_sub(running))
                .collect();
            for i in ready {
                waiting.remove(&i);
                running += 1;
                let mut back = Back {
                    to: to.clone(),
                    job: i,
                    result: None,
                };
                match (work(i), scope) {
                    (Work::Here(job), _) => back.result = Some(job()),
                    (Work::Apart(job), None) => back.result = Some(job()),
                    (Work::Apart(job), Some(scope)) => {
                        let log = log.clone();
                        scope.spawn(move |_| {
                            let mut back = back;
                            back.result = Some(dispatcher::with_default(&log, job));
                        });
                    }
                }
            }
            let Ok((i, result)) = results.recv() else {
                break;
            };
            running -= 1;
            finished.insert(i);
            if let Some(slot) = ended.get_mut(i) {
                *slot = Some(result);
            }
            while let Some(result) = ended.get_mut(next).and_then(Option::take) {
                done(next, result);
                next += 1;
            }
        }
    };
    match &pool {
        Some(pool) => pool.in_place_scope(|scope| caller(Some(scope))),
        None => caller(None),
    }
}

#[cfg(test)]
mod tests;
