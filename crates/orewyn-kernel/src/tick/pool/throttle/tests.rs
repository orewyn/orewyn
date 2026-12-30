use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use super::*;

/// How long a test waits for the threads before it gives up.
const PATIENCE: Duration = Duration::from_secs(30);

fn limit(pool: &Pool) -> usize {
    let throttle = pool.throttle();
    throttle.limit(&throttle.lock())
}

fn on_time(pool: &Pool, ticks: u32) {
    for _ in 0..ticks {
        pool.ticked(false);
    }
}

/// Steps that say that they started and then wait to be let go.
struct Gated {
    started: Receiver<usize>,
    go: Sender<()>,
}

fn gated(pool: &Pool, steps: usize) -> Gated {
    let (started_tx, started) = channel();
    let (go, wait) = channel();
    let wait = Arc::new(Mutex::new(wait));
    let running = Arc::new(AtomicUsize::new(0));
    for _ in 0..steps {
        let (started, wait, running) =
            (started_tx.clone(), Arc::clone(&wait), Arc::clone(&running));
        pool.step(move || {
            let _ = started.send(running.fetch_add(1, Ordering::SeqCst) + 1);
            // An error: the test is over.
            let _ = wait.lock().unwrap().recv_timeout(PATIENCE);
            running.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Gated { started, go }
}

#[test]
fn a_late_tick_lowers_the_limit_and_ticks_on_time_raise_it_within_half_and_all() {
    for (threads, least) in [(1, 1), (2, 1), (3, 2), (4, 2), (7, 4)] {
        let pool = Pool::single().with_beside(threads);
        assert_eq!(limit(&pool), threads);
        for _ in 0..threads + 2 {
            pool.ticked(true);
        }
        assert_eq!(limit(&pool), least, "of {threads}");
        on_time(&pool, RECOVERY * u32::try_from(threads + 2).unwrap());
        assert_eq!(limit(&pool), threads);
    }
}

#[test]
fn only_a_run_of_ticks_on_time_raises_the_limit_by_one() {
    let pool = Pool::single().with_beside(4);
    pool.ticked(true);
    pool.ticked(true);
    on_time(&pool, RECOVERY - 1);
    assert_eq!(limit(&pool), 2);
    pool.ticked(true);
    on_time(&pool, RECOVERY - 1);
    assert_eq!(limit(&pool), 2);
    on_time(&pool, 1);
    assert_eq!(limit(&pool), 3);
}

#[test]
fn every_step_runs_after_the_limit_fell_and_rose_again() {
    let pool = Pool::single().with_beside(4);
    pool.ticked(true);
    pool.ticked(true);
    let steps = gated(&pool, 12);
    let next = || steps.started.recv_timeout(PATIENCE).unwrap();
    let mut at_once = [next(), next()];
    at_once.sort_unstable();
    assert_eq!(at_once, [1, 2]);
    assert!(
        steps
            .started
            .recv_timeout(Duration::from_millis(100))
            .is_err()
    );
    // Room for a third: one that was put aside starts, with no step ending.
    on_time(&pool, RECOVERY);
    assert_eq!(next(), 3);
    for _ in 0..12 {
        steps.go.send(()).unwrap();
    }
    for _ in 3..12 {
        assert!(next() <= 3);
    }
}

#[test]
fn a_read_is_not_held_back() {
    let pool = Pool::single().with_beside(4);
    pool.ticked(true);
    pool.ticked(true);
    let steps = gated(&pool, 8);
    for _ in 0..2 {
        steps.started.recv_timeout(PATIENCE).unwrap();
    }
    let (read, done) = channel();
    pool.beside(move || {
        let _ = read.send(());
    });
    done.recv_timeout(PATIENCE).unwrap();
}
