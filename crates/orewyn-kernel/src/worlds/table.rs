//! A table that the kernel changes and plugins read: a view shares it until it next changes
//! ([ADR-0578](../../../../docs/adr/ADR-0578-plugins-read-a-published-view.md)).

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, LockResult, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// The error of a lock that a panic left behind.
pub(super) fn lock_err() -> String {
    "the world service is unavailable".to_owned()
}

/// A lock around a shared value. Sharing it with a view copies a pointer. The first change
/// after that copies the value, so a large one has to be a persistent map (`imbl`), whose
/// copy costs nothing and whose change costs what changed.
#[derive(Debug, Default)]
pub(crate) struct Table<T>(RwLock<Arc<T>>);

/// The right to change a [`Table`]. A change, not the guard, unshares the value.
pub(crate) struct Writer<'a, T>(RwLockWriteGuard<'a, Arc<T>>);

impl<T> Deref for Writer<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Writer<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> Table<T> {
    pub(crate) fn read(&self) -> LockResult<RwLockReadGuard<'_, Arc<T>>> {
        self.0.read()
    }

    pub(crate) fn write(&self) -> Result<Writer<'_, T>, PoisonError<()>> {
        self.0.write().map(Writer).map_err(|_| PoisonError::new(()))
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
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// A table that holds what this one holds now.
    pub(super) fn freeze(&self) -> Self {
        Self(RwLock::new(self.share()))
    }

    /// Whether nothing was changed between the freeze of `frozen` and now.
    pub(super) fn same(&self, frozen: &Self) -> bool {
        Arc::ptr_eq(&self.share(), &frozen.share())
    }
}
