//! The names of the cookies that the edge asks a client for at login. The
//! kernel knows them from the plugins that are on; the edge reads them.

use std::sync::{Arc, PoisonError, RwLock};

use super::{EdgeEvents, EdgeLink};

pub(super) type Wanted = Arc<RwLock<Arc<[String]>>>;

impl EdgeEvents {
    /// Replaces the names, when the set of plugins changes.
    pub fn want_cookies(&self, names: Vec<String>) {
        *self.cookies.write().unwrap_or_else(PoisonError::into_inner) = names.into();
    }
}

impl EdgeLink {
    /// The names to ask a client for.
    #[must_use]
    pub fn wanted_cookies(&self) -> Arc<[String]> {
        self.cookies
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
