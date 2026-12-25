//! The player list of an instance as everyone sees it. The kernel publishes it, and a
//! game instance sends it to its proxies.

use std::sync::Arc;

use tokio::sync::watch;

use super::{EdgeEvents, EdgeLink};
use crate::model::TabListing;

pub(super) type Published = watch::Sender<Arc<[TabListing]>>;

impl EdgeEvents {
    /// Replaces the list; readers wake only when it differs.
    pub fn list_players(&self, list: Vec<TabListing>) {
        self.said.listing.send_if_modified(|shown| {
            let differs = **shown != *list;
            if differs {
                *shown = list.into();
            }
            differs
        });
    }
}

impl EdgeLink {
    /// The list, and every change of it.
    #[must_use]
    pub fn listed_players(&self) -> watch::Receiver<Arc<[TabListing]>> {
        self.said.listing.subscribe()
    }
}
