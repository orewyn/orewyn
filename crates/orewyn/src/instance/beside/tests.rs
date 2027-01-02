use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::Beside;

type Written = Arc<Mutex<Vec<(u8, u8)>>>;
type Gated = (Beside<u8, u8>, Sender<bool>, Written);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A queue whose write waits for a word from the test, and what it wrote.
fn gated() -> io::Result<Gated> {
    let (go, gate): (Sender<bool>, Receiver<bool>) = channel();
    let gate = Mutex::new(gate);
    let written = Arc::new(Mutex::new(Vec::new()));
    let theirs = Arc::clone(&written);
    let queue = Beside::start(
        "test",
        Box::new(move |&k: &u8, &v: &u8| {
            if !lock(&gate).recv().unwrap_or(true) {
                return Err("no disk".to_owned());
            }
            lock(&theirs).push((k, v));
            Ok(())
        }),
    );
    Ok((queue?, go, written))
}

/// What is there to read and what is written, before and after the write goes through.
type Seen = (Option<u8>, usize, Option<u8>, Option<(u8, u8)>);

fn put_twice() -> io::Result<Seen> {
    let (queue, go, written) = gated()?;
    queue.put(1, 1);
    queue.put(1, 2);
    let (waiting, before) = (queue.pending(&1).map(|v| *v), lock(&written).len());
    drop(go);
    queue.flush();
    let after = queue.pending(&1).map(|v| *v);
    let last = lock(&written).last().copied();
    Ok((waiting, before, after, last))
}

#[test]
fn a_put_does_not_wait_and_the_value_is_there_until_written() {
    assert_eq!(put_twice().ok(), Some((Some(2), 0, None, Some((1, 2)))));
}

/// What a failed write leaves, and what the next try does.
type Retried = (u64, Vec<u8>, Option<u8>, Vec<u8>, Vec<(u8, u8)>);

fn fail_once() -> io::Result<Retried> {
    let (queue, go, written) = gated()?;
    queue.put(1, 7);
    go.send(false).map_err(io::Error::other)?;
    queue.wait(&1);
    let failures = queue.take_failures();
    let (failed, kept) = (queue.failed(), queue.pending(&1).map(|v| *v));
    go.send(true).map_err(io::Error::other)?;
    queue.flush();
    let all = lock(&written).clone();
    Ok((failures, failed, kept, queue.failed(), all))
}

#[test]
fn a_failed_write_is_kept_counted_and_tried_again() {
    let expected = (1, vec![1], Some(7), Vec::new(), vec![(1, 7)]);
    assert_eq!(fail_once().ok(), Some(expected));
}
