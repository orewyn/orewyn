//! What the kernel says to the edge outside the players' queues. Here: the names of the
//! cookies that the edge asks a client for at login, which the kernel knows from the
//! plugins that are on.

use std::sync::{Arc, PoisonError, RwLock};

use super::{EdgeEvents, EdgeLink, listing};

#[derive(Debug, Clone, Default)]
pub(super) struct Said {
    cookies: Arc<RwLock<Arc<[String]>>>,
    pub(super) listing: listing::Published,
    pub(super) online: listing::Online,
}

impl EdgeEvents {
    /// Replaces the names, when the set of plugins changes.
    pub fn want_cookies(&self, names: Vec<String>) {
        *self
            .said
            .cookies
            .write()
            .unwrap_or_else(PoisonError::into_inner) = names.into();
    }
}

impl EdgeLink {
    /// The names to ask a client for.
    #[must_use]
    pub fn wanted_cookies(&self) -> Arc<[String]> {
        self.said
            .cookies
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
