//! The level of a call, shared with the thread of the plugin.

use std::sync::{Arc, Mutex, PoisonError};

use super::level::Level;

/// The blocks of one world as they are lent to a call, which the tick and the thread of the
/// plugin share. Each use locks them for its own length only.
#[derive(Clone, Default)]
pub struct Lent(Arc<Mutex<Option<Box<Level>>>>);

impl Lent {
    pub(crate) fn new(level: Box<Level>) -> Self {
        Self(Arc::new(Mutex::new(Some(level))))
    }

    /// Does `use_it` with the blocks.
    ///
    /// # Errors
    ///
    /// The tick has taken the blocks back, or what `use_it` says.
    pub fn with<T>(
        &self,
        use_it: impl FnOnce(&mut Level) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut level = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        use_it(level.as_deref_mut().ok_or("the call is over")?)
    }

    /// Takes the blocks back; every later use fails.
    pub(crate) fn take(&self) -> Option<Box<Level>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}
