//! The dialogs that `host:dialogs` shows by their ID.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_datapack::Packs;

use super::Worlds;

/// The data packs, whose dialogs are shown from their files, and the names of the dialog
/// registry in the order the client numbers them.
#[derive(Clone, Debug)]
pub struct DialogIds {
    /// The data packs of the instance.
    pub packs: Arc<Packs>,
    /// The dialogs that the client has.
    pub registry: Arc<[String]>,
    /// The dialogs of each dialog tag.
    pub tags: Arc<BTreeMap<String, Vec<String>>>,
}

impl Worlds {
    /// Gives the dialogs that `host:dialogs` shows by their ID.
    pub fn set_dialogs(&self, dialogs: DialogIds) {
        self.dialogs.set(Some(dialogs));
    }

    /// The dialogs, when this instance has them.
    #[must_use]
    pub fn dialogs(&self) -> Option<DialogIds> {
        self.dialogs.read().ok().and_then(|d| (**d).clone())
    }
}
