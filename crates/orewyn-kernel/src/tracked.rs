//! A map by player that notes which rows were handed out to be changed, so that a
//! publication looks at those and no call site has to say so
//! ([ADR-3779](../../../docs/adr/ADR-3779-a-post-publishes-the-players-that-changed.md)).

use std::collections::btree_map::{self, Entry};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;

#[derive(Debug, Clone)]
pub(crate) struct Tracked<V> {
    map: BTreeMap<EntityId, V>,
    touched: BTreeSet<EntityId>,
    /// Every row was handed out.
    all: bool,
}

impl<V> Default for Tracked<V> {
    fn default() -> Self {
        Self {
            map: BTreeMap::new(),
            touched: BTreeSet::new(),
            all: false,
        }
    }
}

/// Reads go to the map. Changes go through the methods below, which note them.
impl<V> Deref for Tracked<V> {
    type Target = BTreeMap<EntityId, V>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl<'a, V> IntoIterator for &'a Tracked<V> {
    type Item = (&'a EntityId, &'a V);
    type IntoIter = btree_map::Iter<'a, EntityId, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.map.iter()
    }
}

impl<V> Extend<(EntityId, V)> for Tracked<V> {
    fn extend<I: IntoIterator<Item = (EntityId, V)>>(&mut self, rows: I) {
        for (key, value) in rows {
            self.insert(key, value);
        }
    }
}

impl<V> Tracked<V> {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the signature of the map"
    )]
    pub(crate) fn get_mut(&mut self, key: &EntityId) -> Option<&mut V> {
        let row = self.map.get_mut(key);
        if row.is_some() {
            self.touched.insert(*key);
        }
        row
    }

    pub(crate) fn entry(&mut self, key: EntityId) -> Entry<'_, EntityId, V> {
        self.touched.insert(key);
        self.map.entry(key)
    }

    pub(crate) fn insert(&mut self, key: EntityId, value: V) -> Option<V> {
        self.touched.insert(key);
        self.map.insert(key, value)
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the signature of the map"
    )]
    pub(crate) fn remove(&mut self, key: &EntityId) -> Option<V> {
        let old = self.map.remove(key);
        if old.is_some() {
            self.touched.insert(*key);
        }
        old
    }

    pub(crate) fn values_mut(&mut self) -> btree_map::ValuesMut<'_, EntityId, V> {
        self.all = true;
        self.map.values_mut()
    }

    /// Notes the rows of which what is published changes without a change of the row.
    pub(crate) fn note(&mut self, which: impl Fn(&V) -> bool) {
        let rows = self.map.iter().filter(|(_, row)| which(row));
        self.touched.extend(rows.map(|(key, _)| *key));
    }

    /// Moves the notes into `into`.
    pub(crate) fn take_touched(&mut self, into: &mut BTreeSet<EntityId>) {
        if std::mem::take(&mut self.all) {
            into.extend(self.map.keys());
        }
        into.append(&mut self.touched);
    }
}

impl<V> Split for Tracked<V> {
    fn split(&mut self, part: &Part) -> Self {
        Self {
            map: self.map.split(part),
            ..Self::default()
        }
    }

    fn join(&mut self, mut other: Self) {
        self.map.append(&mut other.map);
        self.touched.append(&mut other.touched);
        self.all |= other.all;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken<V>(map: &mut Tracked<V>) -> Vec<EntityId> {
        let mut into = BTreeSet::new();
        map.take_touched(&mut into);
        into.into_iter().collect()
    }

    #[test]
    fn notes_the_rows_that_were_handed_out() {
        let [a, b, c] = [1, 2, 3].map(EntityId);
        let mut map = Tracked::default();
        map.extend([(a, 1), (b, 2)]);
        assert_eq!(taken(&mut map), [a, b]);
        assert_eq!(map.get(&a), Some(&1));
        assert_eq!(map.get_mut(&c), None);
        assert!(taken(&mut map).is_empty());
        map.get_mut(&b);
        map.remove(&a);
        assert_eq!(taken(&mut map), [a, b]);
        map.values_mut().for_each(|v| *v += 1);
        assert_eq!(taken(&mut map), [b]);
        map.note(|&v| v > 100);
        assert!(taken(&mut map).is_empty());
    }
}
