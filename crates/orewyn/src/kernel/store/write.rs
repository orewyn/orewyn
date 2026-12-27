//! Writing and taking off the components of one entity.

use std::sync::Arc;

use super::{ComponentArray, EntityId, Store, StoreError};

impl Store {
    /// Sets a component of an entity, adding it if the entity has none.
    ///
    /// # Errors
    ///
    /// Fails if the entity or the type does not exist or the row has the wrong size.
    pub fn set(&mut self, id: EntityId, component: &str, row: &[u8]) -> Result<(), StoreError> {
        let Some(&number) = self.numbers.get(component) else {
            return Err(StoreError::UnknownComponent(component.to_owned()));
        };
        self.set_column(id, number, row)
    }

    /// [`Store::set`] by the number of the component.
    ///
    /// # Errors
    ///
    /// As [`Store::set`].
    pub(crate) fn set_column(
        &mut self,
        id: EntityId,
        number: usize,
        row: &[u8],
    ) -> Result<(), StoreError> {
        if self.live.binary_search(&id).is_err() {
            return Err(StoreError::NoEntity(id));
        }
        self.check_column(number, row)?;
        self.changed.push(id);
        let array = self.arrays.get_mut(number).and_then(Option::as_mut);
        // A row that stays as it is must not copy an array that a view shares.
        let changed = array.filter(|a| a.get(id) != Some(row));
        if changed.is_some_and(|a| Arc::make_mut(a).set(id, row)) {
            self.layout = self.layout.wrapping_add(1);
        }
        Ok(())
    }

    /// Whether the component type exists and `row` has its size.
    pub(super) fn check(&self, component: &str, row: &[u8]) -> Result<(), StoreError> {
        let Some(&number) = self.numbers.get(component) else {
            return Err(StoreError::UnknownComponent(component.to_owned()));
        };
        self.check_column(number, row)
    }

    fn check_column(&self, number: usize, row: &[u8]) -> Result<(), StoreError> {
        let name = || {
            let found = self.numbers.iter().find(|(_, n)| **n == number);
            found.map_or_else(String::new, |(name, _)| name.clone())
        };
        let Some(size) = self.column(number).map(ComponentArray::size) else {
            return Err(StoreError::UnknownComponent(name()));
        };
        if row.len() != size {
            return Err(StoreError::WrongSize {
                component: name(),
                expected: size,
                got: row.len(),
            });
        }
        Ok(())
    }

    /// Takes a component off an entity.
    pub(crate) fn unset(&mut self, id: EntityId, component: &str) {
        let number = self.numbers.get(component);
        if let Some(a) = number
            .and_then(|&n| self.arrays.get_mut(n)?.as_mut())
            .filter(|a| a.get(id).is_some())
        {
            Arc::make_mut(a).remove(id);
            self.changed.push(id);
            self.layout = self.layout.wrapping_add(1);
        }
    }
}
