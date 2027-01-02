//! The component store as a view holds it: the arrays, the entities and the layout version
//! ([ADR-0668](../../../../docs/adr/ADR-0668-the-view-holds-the-component-store.md)).

use std::sync::Arc;

use crate::kernel::handles::SharedHandles;

use super::{ComponentArray, EntityId, Store};

#[cfg(test)]
mod tests;

/// The store as it was at one publication. The arrays are shared with the store until it
/// next changes them.
#[derive(Debug, Clone, Default)]
pub struct ComponentView {
    #[allow(
        clippy::rc_buffer,
        reason = "`Arc<[_]>` would copy the list at each spawn, not once after a publication"
    )]
    live: Arc<Vec<EntityId>>,
    arrays: Vec<Option<Arc<ComponentArray>>>,
    layout: u64,
}

impl ComponentView {
    /// The array of a component, by its number.
    pub(crate) fn column(&self, number: usize) -> Option<&ComponentArray> {
        self.arrays.get(number)?.as_deref()
    }

    /// Every entity of the view, in ID order.
    pub(crate) fn entities(&self) -> &[EntityId] {
        &self.live
    }

    /// As [`Store::layout_version`].
    pub(crate) const fn layout_version(&self) -> u64 {
        self.layout
    }

    /// Whether nothing changed between the two publications.
    pub(crate) fn same(&self, other: &Self) -> bool {
        let same_array = |(a, b): (&Option<_>, &Option<_>)| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.layout == other.layout
            && Arc::ptr_eq(&self.live, &other.live)
            && self.arrays.len() == other.arrays.len()
            && self.arrays.iter().zip(&other.arrays).all(same_array)
    }
}

impl Store {
    /// Gives every entity that appeared since the last call its handle.
    pub(crate) fn issue_handles(&mut self, handles: &SharedHandles) {
        for id in std::mem::take(&mut self.entered) {
            if self.exists(id) {
                let _ = handles.ensure(id);
            }
        }
    }

    /// The store as it stands, for a view: copies one pointer for each array. Every entity
    /// of it gets its handle first, so that packing rows from the view issues none.
    pub fn publish(&mut self, handles: &SharedHandles) -> ComponentView {
        self.issue_handles(handles);
        ComponentView {
            live: Arc::clone(&self.live),
            arrays: self.arrays.clone(),
            layout: self.layout,
        }
    }
}
