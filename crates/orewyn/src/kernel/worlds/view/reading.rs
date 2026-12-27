//! The view that one call of a plugin reads.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::super::Worlds;

/// Holds the view of the call that runs, from its first read to its end. All reads of a
/// handler come from it, until the handler asks for the newest.
#[derive(Debug, Clone, Default)]
pub(crate) struct Reading(Arc<Mutex<Held>>);

#[derive(Debug, Default)]
struct Held {
    view: Option<Arc<Worlds>>,
    /// The view was given to the call, and no newer one has what it holds.
    given: bool,
}

impl Reading {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The view that `plugin` reads now.
    pub(crate) fn of(&self, live: &Worlds, plugin: &str) -> Arc<Worlds> {
        let mut held = self.held();
        Arc::clone(held.view.get_or_insert_with(|| live.view_for(plugin)))
    }

    /// Makes the call that runs read `view`, also when it asks for the newest.
    pub(crate) fn give(&self, view: Arc<Worlds>) {
        *self.held() = Held {
            view: Some(view),
            given: true,
        };
    }

    /// Moves to the newest view, and keeps none. Returns its number.
    pub(crate) fn latest(&self, live: &Worlds, plugin: &str) -> u64 {
        live.readers().kept.remove(plugin);
        let mut held = self.held();
        if let Some(view) = held.view.as_ref().filter(|_| held.given) {
            return view.view_number();
        }
        let view = live.latest_view();
        let number = view.view_number();
        held.view = Some(view);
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
        *self.held() = Held::default();
    }
}
