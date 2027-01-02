//! What one tick of the tracker found: one entry for each entity that has
//! something to tell, with the watchers to tell it to.

use std::ops::Range;

use super::update::{Sent, Update};
use crate::kernel::store::EntityId;

/// The news of one entity.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The entity.
    pub entity: EntityId,
    /// The state to spawn it with, when a watcher starts to see it. It is the
    /// state before this tick's update, which that watcher gets too.
    pub spawn: Option<Sent>,
    /// The update for every watcher that sees it, encoded once.
    pub update: Option<Update>,
    pub(super) appeared: Range<usize>,
    pub(super) viewers: Range<usize>,
    pub(super) places: Range<usize>,
    pub(super) gone: Range<usize>,
}

/// The news of one tick. A caller sends, for each entry and in this order:
/// the spawn to [`Report::appeared`], the update to [`Report::viewers`], the
/// removal to [`Report::disappeared`]. Every list is in ID order.
#[derive(Debug, Default, Clone)]
pub struct Report {
    pub(super) entries: Vec<Entry>,
    pub(super) watchers: Vec<EntityId>,
    pub(super) places: Vec<u32>,
    pub(super) examined: u64,
}

impl Report {
    /// The entries, in entity-ID order.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The watchers that start to see the entity.
    #[must_use]
    pub fn appeared(&self, entry: &Entry) -> &[EntityId] {
        self.list(&entry.appeared)
    }

    /// Every watcher that sees the entity now, the new ones included.
    #[must_use]
    pub fn viewers(&self, entry: &Entry) -> &[EntityId] {
        self.list(&entry.viewers)
    }

    /// Where each of [`Report::viewers`] is among the watchers that the tick was given, in the
    /// same order. A caller that keeps something for each watcher finds it without a search.
    #[must_use]
    pub fn places(&self, entry: &Entry) -> &[u32] {
        self.places.get(entry.places.clone()).unwrap_or_default()
    }

    /// The watchers that stop seeing the entity.
    #[must_use]
    pub fn disappeared(&self, entry: &Entry) -> &[EntityId] {
        self.list(&entry.gone)
    }

    /// How many pairs of watcher and nearby entity the tick tested: the cost
    /// of visibility, which tests hold near linear.
    #[must_use]
    pub const fn examined(&self) -> u64 {
        self.examined
    }

    fn list(&self, range: &Range<usize>) -> &[EntityId] {
        self.watchers.get(range.clone()).unwrap_or_default()
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.watchers.clear();
        self.places.clear();
        self.examined = 0;
    }

    /// Appends the IDs of `of` that are not in `without`; both are sorted.
    pub(super) fn push_difference(
        &mut self,
        of: &[EntityId],
        without: &[EntityId],
    ) -> Range<usize> {
        let start = self.watchers.len();
        let mut others = without.iter().peekable();
        for &id in of {
            while others.next_if(|&&o| o < id).is_some() {}
            if others.peek() != Some(&&id) {
                self.watchers.push(id);
            }
        }
        start..self.watchers.len()
    }

    /// Appends places of watchers as they are.
    pub(super) fn push_places(&mut self, places: &[u32]) -> Range<usize> {
        let start = self.places.len();
        self.places.extend_from_slice(places);
        start..self.places.len()
    }

    /// Appends IDs as they are.
    pub(super) fn push_all(&mut self, ids: &[EntityId]) -> Range<usize> {
        let start = self.watchers.len();
        self.watchers.extend_from_slice(ids);
        start..self.watchers.len()
    }
}
