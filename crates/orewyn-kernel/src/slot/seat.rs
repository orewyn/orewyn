//! What a plugin's letters work on: its instance and what it has been sent.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use crate::kernel::plugin::PluginInstance;
use crate::kernel::query::QueryState;

/// The instance of one plugin and the rows that it has. A thread of the plugins holds the
/// instance while a call runs; the tick takes it only where nothing can be running.
pub(crate) struct Seat {
    instance: Mutex<Box<dyn PluginInstance>>,
    state: Mutex<QueryState>,
}

impl Seat {
    pub(crate) fn new(instance: Box<dyn PluginInstance>) -> Self {
        Self {
            instance: Mutex::new(instance),
            state: Mutex::default(),
        }
    }

    /// Waits for the instance.
    pub(crate) fn instance(&self) -> MutexGuard<'_, Box<dyn PluginInstance>> {
        self.instance.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The instance, unless a call runs.
    pub(crate) fn idle(&self) -> Option<MutexGuard<'_, Box<dyn PluginInstance>>> {
        match self.instance.try_lock() {
            Ok(instance) => Some(instance),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// The rows that the plugin has. A thread holds them only while it packs.
    pub(crate) fn state(&self) -> MutexGuard<'_, QueryState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
