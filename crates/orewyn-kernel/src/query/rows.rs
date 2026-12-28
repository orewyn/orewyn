//! The rows that a query matches and their columns, and the query with its components
//! looked up.

use orewyn_contracts::Query;

use crate::kernel::store::{ComponentArray, ComponentView, EntityId, Store};

/// A walk over a sorted array that answers "does this ID have a row?" for
/// IDs in ascending order, in one pass over the array.
struct Cursor<'a> {
    ids: &'a [EntityId],
    at: usize,
}

impl Cursor<'_> {
    fn has(&mut self, id: EntityId) -> bool {
        while self.ids.get(self.at).is_some_and(|x| *x < id) {
            self.at += 1;
        }
        self.ids.get(self.at) == Some(&id)
    }
}

/// The entities that a query matches, in ID order. The cost is linear in
/// the sizes of the arrays that the query names.
#[must_use]
pub fn matching_rows(store: &Store, q: &Query) -> Vec<EntityId> {
    let ids = |names: &[String]| -> Vec<&[EntityId]> {
        names
            .iter()
            .map(|n| store.array(n).map_or(&[][..], ComponentArray::ids))
            .collect()
    };
    let mut required = ids(&q.read);
    required.extend(ids(&q.with));
    intersect(store.entities(), &required, &ids(&q.without))
}

/// The entities that are in every `required` list and in no `excluded` one.
fn intersect(
    all: &[EntityId],
    required: &[&[EntityId]],
    excluded: &[&[EntityId]],
) -> Vec<EntityId> {
    let driver = required
        .iter()
        .min_by_key(|ids| ids.len())
        .copied()
        .unwrap_or(all);
    let mut need: Vec<Cursor> = required.iter().map(|ids| Cursor { ids, at: 0 }).collect();
    let mut deny: Vec<Cursor> = excluded.iter().map(|ids| Cursor { ids, at: 0 }).collect();
    driver
        .iter()
        .copied()
        .filter(|id| need.iter_mut().all(|c| c.has(*id)) && !deny.iter_mut().any(|c| c.has(*id)))
        .collect()
}

fn ids_of(view: &ComponentView, number: usize) -> &[EntityId] {
    view.column(number).map_or(&[], ComponentArray::ids)
}

/// The bytes of one component for the given rows, one row after another.
#[must_use]
pub fn pack_column(store: &Store, component: &str, rows: &[EntityId]) -> Vec<u8> {
    store
        .array(component)
        .map_or_else(Vec::new, |array| pack(array, rows))
}

pub(super) fn pack(array: &ComponentArray, rows: &[EntityId]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rows.len().saturating_mul(array.size()));
    let mut at = 0usize;
    for id in rows {
        while array.ids().get(at).is_some_and(|x| x < id) {
            at += 1;
        }
        if array.ids().get(at) == Some(id) {
            out.extend_from_slice(array.row(at).unwrap_or_default());
        }
    }
    out
}

/// A component of a query: its name, which the guest reads, and its number in the store.
pub(crate) type Component = (String, usize);

/// A query with its components looked up.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub(super) name: String,
    pub(super) read: Vec<Component>,
    with: Vec<usize>,
    without: Vec<usize>,
    pub(super) write: Vec<Component>,
}

impl Plan {
    pub(super) fn new(name: &str, q: &Query, store: &mut Store) -> Self {
        let mut named = |all: &[String]| -> Vec<Component> {
            all.iter().map(|c| (c.clone(), store.number(c))).collect()
        };
        let numbers = |all: Vec<Component>| all.into_iter().map(|c| c.1).collect();
        Self {
            name: name.to_owned(),
            read: named(&q.read),
            with: numbers(named(&q.with)),
            without: numbers(named(&q.without)),
            write: named(&q.write),
        }
    }

    pub(super) fn matching(&self, view: &ComponentView) -> Vec<EntityId> {
        let required: Vec<_> = self
            .read
            .iter()
            .map(|c| c.1)
            .chain(self.with.iter().copied())
            .map(|n| ids_of(view, n))
            .collect();
        let excluded: Vec<_> = self.without.iter().map(|&n| ids_of(view, n)).collect();
        intersect(view.entities(), &required, &excluded)
    }
}
