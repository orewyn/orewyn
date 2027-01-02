//! The entity and component store.
//!
//! An entity is a stable 64-bit ID. A component type is one dense array of
//! fixed-size rows, sorted by entity ID, so every iteration is in stable ID
//! order and never touches a hash map.

mod array;
mod error;
mod staged;
mod view;
mod write;

mod noted;

pub(crate) use noted::Noted;

use std::collections::BTreeMap;
use std::sync::Arc;

pub use array::ComponentArray;
pub use error::StoreError;
pub(crate) use staged::Staged;
pub use view::ComponentView;

/// A stable 64-bit entity ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

/// The store.
#[derive(Debug, Default)]
pub struct Store {
    next: u64,
    /// Every live entity, in ID order. Shared with the views until it next changes.
    #[allow(
        clippy::rc_buffer,
        reason = "`Arc<[_]>` would copy the list at each spawn, not once after a publication"
    )]
    live: Arc<Vec<EntityId>>,
    /// The number of each component that was ever named: its place in `arrays`.
    numbers: BTreeMap<String, usize>,
    /// `None` for a component that is named and not defined.
    arrays: Vec<Option<Arc<ComponentArray>>>,
    layout: u64,
    /// Those whose components changed since [`Store::take_changed`].
    changed: Vec<EntityId>,
    /// A whole component type changed.
    all_changed: bool,
    /// Entities made since the last [`Store::publish`], which have no handle yet.
    entered: Vec<EntityId>,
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
        match self.array(name) {
            Some(a) if a.size() != size => Err(StoreError::WrongSize {
                component: name.to_owned(),
                expected: a.size(),
                got: size,
            }),
            Some(_) => Ok(()),
            None => {
                self.put(name, Some(ComponentArray::new(size)));
                Ok(())
            }
        }
    }

    /// The number of a component, which stays for as long as the store does.
    pub(crate) fn number(&mut self, name: &str) -> usize {
        if let Some(&number) = self.numbers.get(name) {
            return number;
        }
        self.arrays.push(None);
        let number = self.arrays.len().saturating_sub(1);
        self.numbers.insert(name.to_owned(), number);
        number
    }

    /// The array of a component, by its number.
    pub(crate) fn column(&self, number: usize) -> Option<&ComponentArray> {
        self.arrays.get(number)?.as_deref()
    }

    fn put(&mut self, name: &str, array: Option<ComponentArray>) {
        let number = self.number(name);
        if let Some(slot) = self.arrays.get_mut(number) {
            *slot = array.map(Arc::new);
        }
    }

    /// Replaces the array of a component with a migrated one.
    pub(crate) fn replace_array(&mut self, name: &str, array: ComponentArray) {
        self.put(name, Some(array));
        self.all_changed = true;
        self.layout = self.layout.wrapping_add(1);
    }

    /// Drops a component type and its rows.
    pub(crate) fn drop_component(&mut self, name: &str) {
        if self.array(name).is_some() {
            self.put(name, None);
            self.all_changed = true;
            self.layout = self.layout.wrapping_add(1);
        }
    }

    /// A new entity with the next ID.
    pub fn spawn(&mut self) -> EntityId {
        self.next = self.next.saturating_add(1);
        let id = EntityId(self.next);
        Arc::make_mut(&mut self.live).push(id);
        self.entered.push(id);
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
            Arc::make_mut(&mut self.live).insert(at, id);
            self.entered.push(id);
            self.layout = self.layout.wrapping_add(1);
        }
    }

    /// Removes an entity and all its components. Returns whether it existed.
    pub fn despawn(&mut self, id: EntityId) -> bool {
        let Ok(at) = self.live.binary_search(&id) else {
            return false;
        };
        Arc::make_mut(&mut self.live).remove(at);
        self.changed.push(id);
        for a in self.arrays.iter_mut().flatten() {
            if a.get(id).is_some() {
                Arc::make_mut(a).remove(id);
            }
        }
        self.layout = self.layout.wrapping_add(1);
        true
    }

    /// The entities whose components changed since the last call, perhaps more than once;
    /// `None` when a whole component type did.
    pub(crate) fn take_changed(&mut self) -> Option<Vec<EntityId>> {
        let changed = std::mem::take(&mut self.changed);
        (!std::mem::take(&mut self.all_changed)).then_some(changed)
    }

    /// Every component of an entity, by name.
    pub(crate) fn rows_of(&self, id: EntityId) -> impl Iterator<Item = (&str, &[u8])> {
        self.numbers
            .iter()
            .filter_map(move |(name, &n)| Some((name.as_str(), self.column(n)?.get(id)?)))
    }

    /// The component of an entity.
    #[must_use]
    pub fn get(&self, id: EntityId, component: &str) -> Option<&[u8]> {
        self.array(component)?.get(id)
    }

    /// The array of a component type.
    #[must_use]
    pub fn array(&self, component: &str) -> Option<&ComponentArray> {
        self.column(*self.numbers.get(component)?)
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
