//! The tags that clients are sent after a reload of the data packs, shared by the kernel and
//! the edge.

use std::sync::{Arc, PoisonError, RwLock};

use super::Tag;

/// Each registry with tags, and each tag with its entry IDs.
pub type Tags = Vec<(String, Vec<Tag>)>;

/// Empty until a reload, while a client that joins gets the tags of the start.
#[derive(Debug, Clone, Default)]
pub struct LiveTags(Arc<RwLock<Option<Arc<Tags>>>>);

impl LiveTags {
    /// Holds `tags` for every holder from now on.
    pub fn set(&self, tags: Arc<Tags>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(tags);
    }

    /// The tags of the last reload; `None` before the first.
    #[must_use]
    pub fn get(&self) -> Option<Arc<Tags>> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
