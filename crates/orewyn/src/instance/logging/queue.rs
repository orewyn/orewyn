//! The lines that wait for the log thread, bounded in bytes
//! ([ADR-3864](../../../docs/adr/ADR-3864-a-log-thread-behind-a-bounded-queue.md)).

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tracing::Level;

use super::logfmt::Record;

/// The bytes that may wait before lines of `info` and below are dropped.
pub(super) const ROOM: usize = 4 << 20;
/// The bytes that may wait at all. A warning or an error is never dropped, so
/// its thread waits here, which only an output that takes nothing brings about.
pub(super) const LIMIT: usize = 16 << 20;

thread_local! {
    static IS_LOG_THREAD: Cell<bool> = const { Cell::new(false) };
}

#[derive(Debug, Default)]
struct State {
    lines: VecDeque<Record>,
    bytes: usize,
    /// Lines are dropped until half of the room is free again, so that the log
    /// does not say it for every other line.
    dropping: bool,
    /// The dropped lines that the log has not said yet.
    dropped: u64,
    queued: u64,
    written: u64,
}

impl State {
    fn add(&mut self, line: Record) {
        self.bytes += line.size();
        self.queued += 1;
        self.lines.push_back(line);
    }

    /// Says in the log how many lines are missing where this is added.
    fn add_dropped(&mut self) {
        let dropped = std::mem::take(&mut self.dropped);
        if dropped > 0 {
            self.add(dropped_line(dropped));
        }
    }

    /// Whether a line of `info` or below, of `size` bytes, finds no room.
    fn drops(&mut self, size: usize, room: usize) -> bool {
        if self.bytes > 0 && self.bytes + size > room {
            self.dropping = true;
        } else if self.bytes <= room / 2 {
            self.dropping = false;
        }
        self.dropped += u64::from(self.dropping);
        self.dropping
    }
}

fn dropped_line(dropped: u64) -> Record {
    Record::own(
        Level::WARN,
        "log lines were dropped: the log could not keep up",
        "minecraft.operation.dropped",
        dropped,
    )
}

#[derive(Debug)]
pub(super) struct Queue {
    state: Mutex<State>,
    /// A line is waiting.
    added: Condvar,
    /// A line is written, and its room is free.
    done: Condvar,
    room: usize,
    limit: usize,
}

impl Queue {
    pub(super) fn new(room: usize, limit: usize) -> Self {
        Self {
            state: Mutex::default(),
            added: Condvar::new(),
            done: Condvar::new(),
            room,
            limit,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn push(&self, line: Record) {
        let size = line.size();
        let mut state = self.state();
        // `Level` orders by how much it says: `trace` is the greatest.
        if line.level >= Level::INFO {
            if state.drops(size, self.room) {
                return;
            }
            state.add_dropped();
        } else if !IS_LOG_THREAD.get() {
            // The log thread never waits for itself.
            let full = |s: &mut State| s.bytes > 0 && s.bytes + size > self.limit;
            state = self
                .done
                .wait_while(state, full)
                .unwrap_or_else(PoisonError::into_inner);
        }
        state.add(line);
        drop(state);
        self.added.notify_one();
    }

    /// Gives `write` every line, in order, for as long as the process runs.
    #[allow(
        clippy::infinite_loop,
        reason = "the log thread lasts as long as the process"
    )]
    pub(super) fn drain(&self, mut write: impl FnMut(&Record)) {
        IS_LOG_THREAD.set(true);
        loop {
            let mut state = self
                .added
                .wait_while(self.state(), |s| s.lines.is_empty() && s.dropped == 0)
                .unwrap_or_else(PoisonError::into_inner);
            if state.lines.is_empty() {
                state.add_dropped();
            }
            let Some(line) = state.lines.pop_front() else {
                continue;
            };
            drop(state);
            write(&line);
            let mut state = self.state();
            state.bytes -= line.size();
            state.written += 1;
            drop(state);
            self.done.notify_all();
        }
    }

    /// Waits until every line logged so far is written, but no longer than
    /// `timeout`. Says whether they are.
    pub(super) fn flush(&self, timeout: Duration) -> bool {
        if IS_LOG_THREAD.get() {
            return false;
        }
        let mut state = self.state();
        state.add_dropped();
        self.added.notify_one();
        let target = state.queued;
        let (_state, waited) = self
            .done
            .wait_timeout_while(state, timeout, |s| s.written < target)
            .unwrap_or_else(PoisonError::into_inner);
        !waited.timed_out()
    }
}
