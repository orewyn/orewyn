//! A table that the kernel changes and plugins read: a view shares it until it next changes
//! ([ADR-0578](../../../../docs/adr/ADR-0578-plugins-read-a-published-view.md)).

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LockResult, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use arc_swap::ArcSwapOption;

use super::mark::Mark;

/// The error of a lock that a panic left behind.
pub(super) fn lock_err() -> String {
    "the world service is unavailable".to_owned()
}

/// A lock around a shared value. Sharing it with a view copies a pointer. The first change
/// after that copies the value, so a large one has to be a persistent map (`imbl`), whose
/// copy costs nothing and whose change costs what changed.
///
/// A change also marks the table and its worlds, so that a publication knows what changed
/// without looking.
#[derive(Debug, Default)]
pub(crate) struct Table<T> {
    value: RwLock<Arc<T>>,
    /// Whether the value changed since the last publication.
    changed: AtomicBool,
    /// What the last publication took.
    published: ArcSwapOption<T>,
    mark: Mark,
}

/// The right to change a [`Table`]. A change, not the guard, unshares the value.
pub(crate) struct Writer<'a, T> {
    value: RwLockWriteGuard<'a, Arc<T>>,
    changed: &'a AtomicBool,
    mark: &'a Mark,
}

impl<T> Deref for Writer<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: Clone> DerefMut for Writer<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // The lock is held, so a publication that sees the marks waits for the change.
        self.changed.store(true, Ordering::Release);
        self.mark.set();
        Arc::make_mut(&mut self.value)
    }
}

impl<T> Table<T> {
    pub(crate) fn read(&self) -> LockResult<RwLockReadGuard<'_, Arc<T>>> {
        self.value.read()
    }

    pub(crate) fn write(&self) -> Result<Writer<'_, T>, PoisonError<()>> {
        let value = self.value.write().map_err(|_| PoisonError::new(()))?;
        Ok(Writer {
            value,
            changed: &self.changed,
            mark: &self.mark,
        })
    }

    /// Replaces the value; a poisoned lock keeps the old one.
    pub(super) fn set(&self, value: T)
    where
        T: Clone,
    {
        if let Ok(mut held) = self.write() {
            *held = value;
        }
    }

    /// The value as it stands, shared.
    pub(super) fn share(&self) -> Arc<T> {
        Arc::clone(&self.value.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// A table that holds what this one holds now.
    pub(super) fn freeze(&self) -> Self {
        Self::holding(self.share())
    }

    fn holding(value: Arc<T>) -> Self {
        Self {
            value: RwLock::new(value),
            changed: AtomicBool::new(false),
            published: ArcSwapOption::empty(),
            mark: Mark::default(),
        }
    }

    /// [`Table::freeze`] for a publication: a table that did not change since the last one
    /// gives what it gave then, and takes no lock.
    pub(super) fn publish(&self) -> Self {
        if !self.changed.swap(false, Ordering::AcqRel)
            && let Some(last) = self.published.load_full()
        {
            return Self::holding(last);
        }
        let now = self.share();
        self.published.store(Some(Arc::clone(&now)));
        Self::holding(now)
    }

    /// Whether the value changed since the last publication.
    pub(super) fn changed(&self) -> bool {
        self.changed.load(Ordering::Acquire)
    }

    /// Marks `mark` at each change from now on.
    pub(super) fn connect(&mut self, mark: &Mark) {
        self.mark = mark.clone();
    }
}
