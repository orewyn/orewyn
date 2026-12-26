//! A table that the kernel changes and plugins read: a view shares it until it next changes
//! ([ADR i1594](../../../../../docs/adr/i1594-plugins-read-a-published-view.md)).

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, LockResult, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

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

    /// The value as it stands, shared.
    fn share(&self) -> Arc<T> {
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

impl<T: PartialEq> Table<T> {
    /// Replaces the value, unless it is the same: a view then stays the newest.
    pub(crate) fn set(&self, value: T) {
        if let Ok(mut held) = self.0.write()
            && **held != value
        {
            *held = Arc::new(value);
        }
    }
}
