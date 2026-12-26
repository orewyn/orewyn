//! The view that one call of a plugin reads.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::super::Worlds;

/// Holds the view of the call that runs, from its first read to its end. All reads of a
/// handler come from it, until the handler asks for the newest.
#[derive(Debug, Clone, Default)]
pub(crate) struct Reading(Arc<Mutex<Option<Arc<Worlds>>>>);

impl Reading {
    fn held(&self) -> MutexGuard<'_, Option<Arc<Worlds>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The view that `plugin` reads now.
    pub(crate) fn of(&self, live: &Worlds, plugin: &str) -> Arc<Worlds> {
        let mut held = self.held();
        Arc::clone(held.get_or_insert_with(|| live.view_for(plugin)))
    }

    /// Moves to the newest view, and keeps none. Returns its number.
    pub(crate) fn latest(&self, live: &Worlds, plugin: &str) -> u64 {
        live.readers().kept.remove(plugin);
        let view = live.latest_view();
        let number = view.view_number();
        *self.held() = Some(view);
        number
    }

    /// Keeps the view of this call for the calls that follow. `name` is told to the plugin
    /// when the view is taken from it, because it holds too much memory.
    ///
    /// # Errors
    ///
    /// A name that is too long.
    pub(crate) fn keep(&self, live: &Worlds, plugin: &str, name: &str) -> Result<u64, String> {
        super::checked_name(name)?;
        let view = self.of(live, plugin);
        let number = view.view_number();
        let kept = (view, name.to_owned());
        live.readers().kept.insert(plugin.to_owned(), kept);
        Ok(number)
    }

    /// The call ended: a view that nobody keeps can be freed.
    pub(crate) fn end(&self) {
        *self.held() = None;
    }
}
