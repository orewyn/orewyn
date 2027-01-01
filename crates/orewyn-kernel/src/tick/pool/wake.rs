//! Tells the kernel thread that a thread beside the ticks has finished something that it may
//! take in before the next tick.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::Thread;

use super::Pool;

/// A flag that wakes one thread.
#[derive(Default)]
pub(crate) struct Wake {
    raised: AtomicBool,
    reader: OnceLock<Thread>,
}

impl Wake {
    /// Makes [`Wake::raise`] unpark this thread from now on.
    pub(crate) fn listen_here(&self) {
        // The kernel has one thread.
        let _ = self.reader.set(std::thread::current());
    }

    pub(crate) fn raise(&self) {
        self.raised.store(true, Ordering::Release);
        if let Some(reader) = self.reader.get() {
            reader.unpark();
        }
    }

    pub(crate) fn is_raised(&self) -> bool {
        self.raised.load(Ordering::Acquire)
    }

    /// What was finished until now is about to be taken in.
    pub(crate) fn lower(&self) {
        self.raised.store(false, Ordering::Release);
    }
}

impl Pool {
    /// The signal that work beside the ticks raises when it has a result.
    pub(crate) fn wake(&self) -> &Arc<Wake> {
        self.wake.get_or_init(Arc::default)
    }
}
