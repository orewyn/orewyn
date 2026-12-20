//! State that a plugin copy keeps between calls.

use core::cell::UnsafeCell;

/// A cell for the state of a plugin, in a `static`.
///
/// A plugin is one WebAssembly component: it has no threads, and the host
/// makes one call at a time and refuses a call into a plugin that is in a
/// call. So nothing can reach the state twice at once.
pub struct Single<T>(UnsafeCell<Option<T>>);

// SAFETY: see the type's documentation: a plugin copy is single threaded
// and not re-entered.
unsafe impl<T> Sync for Single<T> {}

impl<T> Single<T> {
    /// An empty cell, for a `static`.
    #[must_use]
    pub const fn new() -> Self {
        Self(UnsafeCell::new(None))
    }

    /// Runs `f` with the state, made by `init` the first time.
    pub fn with<R>(&self, init: impl FnOnce() -> T, f: impl FnOnce(&mut T) -> R) -> R {
        // SAFETY: no other reference exists, as the type's documentation says.
        let slot = unsafe { &mut *self.0.get() };
        f(slot.get_or_insert_with(init))
    }
}

impl<T> Default for Single<T> {
    fn default() -> Self {
        Self::new()
    }
}
