//! Whether anything that a view shows changed since the last publication.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set by every change of the worlds, and taken by a publication.
#[derive(Debug, Clone, Default)]
pub(crate) struct Mark(Arc<AtomicBool>);

impl Mark {
    pub(super) fn set(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether it was set, and clears it. One read when it was not.
    pub(super) fn take(&self) -> bool {
        self.0.load(Ordering::Acquire) && self.0.swap(false, Ordering::AcqRel)
    }
}
