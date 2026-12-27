//! The trap count and the pause of one plugin, shared by its copies.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::kernel::TrapSignal;

/// Traps since the kernel last asked.
#[derive(Default)]
pub struct Traps {
    count: AtomicU32,
    signal: OnceLock<TrapSignal>,
    /// Outside the cell's lock, so the kernel never waits for a call to set it.
    paused: AtomicBool,
}

impl Traps {
    /// Counts a trap and tells the kernel.
    pub(crate) fn add(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.tell();
    }

    pub(crate) fn take(&self) -> u32 {
        self.count.swap(0, Ordering::Relaxed)
    }

    pub(crate) fn report_to(&self, signal: &TrapSignal) {
        // A plugin has one kernel, so a second call brings the same signal.
        let _ = self.signal.set(TrapSignal::clone(signal));
        // A trap of the start came before the signal.
        if self.count.load(Ordering::Relaxed) > 0 {
            self.tell();
        }
    }

    pub(crate) fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub(crate) fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Makes the kernel look at the plugin in this or the next tick.
    pub(crate) fn tell(&self) {
        if let Some(signal) = self.signal.get() {
            signal.store(true, Ordering::Relaxed);
        }
    }
}
