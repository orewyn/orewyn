//! The player list of an instance as everyone sees it. The kernel publishes it, and a
//! game instance sends it to its proxies.

use std::sync::Arc;

use tokio::sync::watch;

use super::{EdgeEvents, EdgeLink};
use crate::model::TabListing;

pub(super) type Published = watch::Sender<Arc<[TabListing]>>;
pub(super) type Online = watch::Sender<Arc<[String]>>;

impl EdgeEvents {
    /// Replaces the names of the players online, listed or not.
    pub fn online_players(&self, names: Vec<String>) {
        self.said.online.send_replace(names.into());
    }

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
    /// The names of the players online, and every change of them.
    #[must_use]
    pub fn online_players(&self) -> watch::Receiver<Arc<[String]>> {
        self.said.online.subscribe()
    }

    /// The list, and every change of it.
    #[must_use]
    pub fn listed_players(&self) -> watch::Receiver<Arc<[TabListing]>> {
        self.said.listing.subscribe()
    }
}
