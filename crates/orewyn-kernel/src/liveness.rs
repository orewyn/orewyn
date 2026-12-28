//! Whether the kernel thread still ticks, for the watchdog that ends the
//! process when it does not
//! ([ADR-0330](../../../docs/adr/ADR-0330-end-a-process-that-no-longer-ticks.md)).

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

const RUNNING: u8 = 0;
const PANICKED: u8 = 1;
const ENDED: u8 = 2;
const ENDED_AFTER_PANIC: u8 = 3;
const STOPPING: u8 = 4;

/// What the kernel thread says about itself. Read and written without a lock,
/// so that a stuck thread never holds up its reader.
#[derive(Debug, Default)]
pub struct Liveness {
    beats: AtomicU64,
    state: AtomicU8,
}

/// Where the kernel thread is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Life {
    /// In its loop.
    Running,
    /// It was told to stop and saves, however long that takes.
    Stopping,
    /// It panicked and saves what it can.
    Panicked,
    /// The thread is done, after a stop.
    Ended,
    /// The thread is done, after a panic.
    EndedAfterPanic,
}

impl Liveness {
    /// Counts one turn of the loop.
    pub(crate) fn beat(&self) {
        self.beats.fetch_add(1, Ordering::Relaxed);
    }

    /// Turns of the loop so far. A number that stays the same while the thread
    /// is [`Life::Running`] means that a tick does not end.
    #[must_use]
    pub fn beats(&self) -> u64 {
        self.beats.load(Ordering::Relaxed)
    }

    /// The instance stops: no more beats are due.
    pub fn stopping(&self) {
        self.state.store(STOPPING, Ordering::SeqCst);
    }

    pub(crate) fn panicked(&self) {
        self.state.store(PANICKED, Ordering::SeqCst);
    }

    /// The tick loop has ended.
    pub fn ended(&self) {
        let after_panic = self.state.load(Ordering::SeqCst) == PANICKED;
        let state = if after_panic {
            ENDED_AFTER_PANIC
        } else {
            ENDED
        };
        self.state.store(state, Ordering::SeqCst);
    }

    /// Where the thread is.
    #[must_use]
    pub fn life(&self) -> Life {
        match self.state.load(Ordering::SeqCst) {
            RUNNING => Life::Running,
            STOPPING => Life::Stopping,
            PANICKED => Life::Panicked,
            ENDED => Life::Ended,
            _ => Life::EndedAfterPanic,
        }
    }
}
