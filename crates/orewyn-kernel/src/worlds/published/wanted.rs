//! A table that the kernel publishes only once a plugin wants it.

use std::sync::atomic::{AtomicBool, Ordering};

use super::super::mark::Mark;
use super::super::table::Table;

/// What the kernel publishes once a plugin wants it.
#[derive(Debug, Default)]
pub struct Wanted<T> {
    wanted: AtomicBool,
    pub(in super::super) of: Table<T>,
}

impl<T> Wanted<T> {
    pub(in super::super) fn want(&self) {
        self.wanted.store(true, Ordering::Relaxed);
    }

    pub(in super::super) fn is_wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    /// A copy for a view.
    pub(in super::super) fn freeze(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.is_wanted()),
            of: self.of.freeze(),
        }
    }

    /// [`Wanted::freeze`] for a publication.
    pub(in super::super) fn publish(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.is_wanted()),
            of: self.of.publish(),
        }
    }

    pub(in super::super) fn changed(&self) -> bool {
        self.of.changed()
    }

    pub(in super::super) fn connect(&mut self, mark: &Mark) {
        self.of.connect(mark);
    }
}
