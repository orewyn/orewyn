//! The entity and component store.
//!
//! An entity is a stable 64-bit ID. A component type is one dense array of
//! fixed-size rows, sorted by entity ID, so every iteration is in stable ID
//! order and never touches a hash map.

mod array;
mod staged;

use std::collections::BTreeMap;

pub use array::ComponentArray;
pub(crate) use staged::Staged;

/// A stable 64-bit entity ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

/// Why a store call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The component type is not defined.
    #[error("unknown component {0}")]
    UnknownComponent(String),
    /// The row has the wrong size.
    #[error("component {component} rows are {expected} bytes, not {got}")]
    WrongSize {
        /// The component.
        component: String,
        /// The size of a row.
        expected: usize,
        /// The size given.
        got: usize,
    },
    /// The entity does not exist.
    #[error("no entity {0:?}")]
    NoEntity(EntityId),
}

/// The store.
#[derive(Debug, Default)]
pub struct Store {
    next: u64,
    live: Vec<EntityId>,
    arrays: BTreeMap<String, ComponentArray>,
    layout: u64,
    /// Those whose components changed since [`Store::take_changed`].
    changed: Vec<EntityId>,
    /// A whole component type changed.
    all_changed: bool,
}

impl Store {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Defines a component type with `size` bytes in each row. Defining it
    /// again with the same size changes nothing.
    ///
    /// # Errors
    ///
    /// Fails if the type exists with another size.
    pub fn define(&mut self, name: &str, size: usize) -> Result<(), StoreError> {
        match self.arrays.get(name) {
            Some(a) if a.size() != size => Err(StoreError::WrongSize {
                component: name.to_owned(),
                expected: a.size(),
                got: size,
            }),
            Some(_) => Ok(()),
            None => {
                self.arrays
                    .insert(name.to_owned(), ComponentArray::new(size));
                Ok(())
            }
        }
    }

    /// Replaces the array of a component with a migrated one.
    pub(crate) fn replace_array(&mut self, name: &str, array: ComponentArray) {
        self.arrays.insert(name.to_owned(), array);
        self.all_changed = true;
        self.layout = self.layout.wrapping_add(1);
    }

    /// Drops a component type and its rows.
    pub(crate) fn drop_component(&mut self, name: &str) {
        if self.arrays.remove(name).is_some() {
            self.all_changed = true;
            self.layout = self.layout.wrapping_add(1);
        }
    }

    /// A new entity with the next ID.
    pub fn spawn(&mut self) -> EntityId {
        self.next = self.next.saturating_add(1);
        let id = EntityId(self.next);
        self.live.push(id);
        self.layout = self.layout.wrapping_add(1);
        id
    }

    /// The next ID, for a thing that clients see but that has no components, such as a
    /// falling block. It is not a live entity, so queries never see it.
    pub(crate) fn reserve(&mut self) -> EntityId {
        self.next = self.next.saturating_add(1);
        EntityId(self.next)
    }

    /// Makes a reserved ID a live entity. Reserved IDs may enter out of order.
    fn enter(&mut self, id: EntityId) {
        if let Err(at) = self.live.binary_search(&id) {
            self.live.insert(at, id);
            self.layout = self.layout.wrapping_add(1);
        }
    }

    /// Removes an entity and all its components. Returns whether it existed.
    pub fn despawn(&mut self, id: EntityId) -> bool {
        let Ok(at) = self.live.binary_search(&id) else {
            return false;
        };
        self.live.remove(at);
        self.changed.push(id);
        for a in self.arrays.values_mut() {
            a.remove(id);
        }
        self.layout = self.layout.wrapping_add(1);
        true
    }

    /// Sets a component of an entity, adding it if the entity has none.
    ///
    /// # Errors
    ///
    /// Fails if the entity or the type does not exist or the row has the wrong size.
    pub fn set(&mut self, id: EntityId, component: &str, row: &[u8]) -> Result<(), StoreError> {
        if self.live.binary_search(&id).is_err() {
            return Err(StoreError::NoEntity(id));
        }
        self.check(component, row)?;
        let Some(array) = self.arrays.get_mut(component) else {
            return Ok(());
        };
        self.changed.push(id);
        if array.set(id, row) {
            self.layout = self.layout.wrapping_add(1);
        }
        Ok(())
    }

    /// Whether the component type exists and `row` has its size.
    fn check(&self, component: &str, row: &[u8]) -> Result<(), StoreError> {
        let array = self
            .arrays
            .get(component)
            .ok_or_else(|| StoreError::UnknownComponent(component.to_owned()))?;
        if row.len() != array.size() {
            return Err(StoreError::WrongSize {
                component: component.to_owned(),
                expected: array.size(),
                got: row.len(),
            });
        }
        Ok(())
    }

    /// Takes a component off an entity.
    pub(crate) fn unset(&mut self, id: EntityId, component: &str) {
        if let Some(a) = self.arrays.get_mut(component)
            && a.get(id).is_some()
        {
            a.remove(id);
            self.changed.push(id);
            self.layout = self.layout.wrapping_add(1);
        }
    }

    /// The entities whose components changed since the last call, perhaps more than once;
    /// `None` when a whole component type did.
    pub(crate) fn take_changed(&mut self) -> Option<Vec<EntityId>> {
        let changed = std::mem::take(&mut self.changed);
        (!std::mem::take(&mut self.all_changed)).then_some(changed)
    }

    /// Every component of an entity, by name.
    pub(crate) fn rows_of(&self, id: EntityId) -> impl Iterator<Item = (&str, &[u8])> {
        self.arrays
            .iter()
            .filter_map(move |(name, a)| Some((name.as_str(), a.get(id)?)))
    }

    /// The component of an entity.
    #[must_use]
    pub fn get(&self, id: EntityId, component: &str) -> Option<&[u8]> {
        self.arrays.get(component)?.get(id)
    }

    /// The array of a component type.
    #[must_use]
    pub fn array(&self, component: &str) -> Option<&ComponentArray> {
        self.arrays.get(component)
    }

    /// Every live entity, in ID order.
    #[must_use]
    pub fn entities(&self) -> &[EntityId] {
        &self.live
    }

    /// Changes whenever an entity appears or goes, or a component appears or goes.
    #[must_use]
    pub const fn layout_version(&self) -> u64 {
        self.layout
    }

    /// Marks the layout as changed, for a change that queries see through
    /// something other than the arrays: a player moved to another world.
    pub fn touch_layout(&mut self) {
        self.layout = self.layout.wrapping_add(1);
    }

    /// Whether the entity exists.
    #[must_use]
    pub fn exists(&self, id: EntityId) -> bool {
        self.live.binary_search(&id).is_ok()
    }
}
