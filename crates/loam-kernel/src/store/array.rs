//! One dense array of fixed-size rows, sorted by entity ID.

use super::EntityId;

/// The rows of one component type.
#[derive(Debug, Clone)]
pub struct ComponentArray {
    size: usize,
    ids: Vec<EntityId>,
    data: Vec<u8>,
    version: u64,
}

impl ComponentArray {
    /// An array from rows that were made elsewhere: `ids` sorted, `data` one
    /// row of `size` bytes for each.
    #[must_use]
    pub(crate) const fn from_parts(size: usize, ids: Vec<EntityId>, data: Vec<u8>) -> Self {
        Self {
            size,
            ids,
            data,
            version: 1,
        }
    }

    pub(super) const fn new(size: usize) -> Self {
        Self {
            size,
            ids: Vec::new(),
            data: Vec::new(),
            version: 0,
        }
    }

    /// Bytes in one row.
    #[must_use]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// The entities that have the component, in ID order.
    #[must_use]
    pub fn ids(&self) -> &[EntityId] {
        &self.ids
    }

    /// The rows, one after another, in the order of [`Self::ids`].
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Changes whenever a row changes, appears or goes.
    #[must_use]
    pub const fn version(&self) -> u64 {
        self.version
    }

    /// The row of an entity.
    #[must_use]
    pub fn get(&self, id: EntityId) -> Option<&[u8]> {
        let at = self.ids.binary_search(&id).ok()?;
        self.row(at)
    }

    /// The row at an index.
    #[must_use]
    pub fn row(&self, at: usize) -> Option<&[u8]> {
        let start = at.checked_mul(self.size)?;
        self.data.get(start..start.checked_add(self.size)?)
    }

    /// Sets the row of an entity. Returns whether the entity had none.
    pub(super) fn set(&mut self, id: EntityId, row: &[u8]) -> bool {
        match self.ids.binary_search(&id) {
            Ok(at) => {
                let start = at.saturating_mul(self.size);
                let end = start.saturating_add(self.size);
                if let Some(dst) = self.data.get_mut(start..end).filter(|d| *d != row) {
                    dst.copy_from_slice(row);
                    self.version = self.version.wrapping_add(1);
                }
                false
            }
            Err(at) => {
                self.ids.insert(at, id);
                let start = at.saturating_mul(self.size);
                self.data.splice(start..start, row.iter().copied());
                self.version = self.version.wrapping_add(1);
                true
            }
        }
    }

    pub(super) fn remove(&mut self, id: EntityId) {
        if let Ok(at) = self.ids.binary_search(&id) {
            self.ids.remove(at);
            let start = at.saturating_mul(self.size);
            self.data.drain(start..start.saturating_add(self.size));
            self.version = self.version.wrapping_add(1);
        }
    }
}
