//! Static queries: which rows a plugin sees, packed into columns.

use std::collections::BTreeMap;

use crate::plugin::Query;

use crate::kernel::handles::SharedHandles;
use crate::kernel::plugin::{ColumnInput, QueryInput};
use crate::kernel::store::{ComponentArray, EntityId, Store};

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
    let empty: &[EntityId] = &[];
    let arrays = |names: &[&Vec<String>]| -> Vec<&[EntityId]> {
        names
            .iter()
            .flat_map(|v| v.iter())
            .map(|n| store.array(n).map_or(empty, ComponentArray::ids))
            .collect()
    };
    let required = arrays(&[&q.read, &q.with]);
    let excluded = arrays(&[&q.without]);
    let driver = required
        .iter()
        .min_by_key(|ids| ids.len())
        .copied()
        .unwrap_or_else(|| store.entities());
    let mut need: Vec<Cursor> = required.iter().map(|ids| Cursor { ids, at: 0 }).collect();
    let mut deny: Vec<Cursor> = excluded.iter().map(|ids| Cursor { ids, at: 0 }).collect();
    driver
        .iter()
        .copied()
        .filter(|id| need.iter_mut().all(|c| c.has(*id)) && !deny.iter_mut().any(|c| c.has(*id)))
        .collect()
}

/// The bytes of one component for the given rows, one row after another.
#[must_use]
pub fn pack_column(store: &Store, component: &str, rows: &[EntityId]) -> Vec<u8> {
    let Some(array) = store.array(component) else {
        return Vec::new();
    };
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

/// What was last sent to one plugin copy for one query.
#[derive(Debug, Default, Clone)]
struct Sent {
    layout: Option<u64>,
    versions: BTreeMap<String, u64>,
}

/// The rows of a plugin's queries, and what its copy already has.
#[derive(Debug, Default)]
pub struct QueryState {
    sent: BTreeMap<String, Sent>,
    rows: BTreeMap<String, (u64, Vec<EntityId>)>,
}

impl QueryState {
    /// Forgets what the copy has: send everything again. Call it after a trap.
    pub fn reset(&mut self) {
        self.sent.clear();
    }

    /// The rows of a query this tick, as last computed.
    #[must_use]
    pub fn rows(&self, query: &str) -> &[EntityId] {
        self.rows.get(query).map_or(&[], |(_, r)| r.as_slice())
    }

    /// Packs every query of a plugin. A column is `None` when it is the
    /// same as the last one sent. `visible` says which entities the plugin
    /// sees: those of its world, or of the worlds it is enabled in.
    pub fn pack(
        &mut self,
        store: &Store,
        handles: &SharedHandles,
        queries: &BTreeMap<String, Query>,
        visible: &dyn Fn(EntityId) -> bool,
    ) -> Vec<QueryInput> {
        let layout = store.layout_version();
        let mut out = Vec::with_capacity(queries.len());
        for (name, q) in queries {
            let cached = self.rows.get(name).is_some_and(|(l, _)| *l == layout);
            if !cached {
                let mut rows = matching_rows(store, q);
                rows.retain(|e| visible(*e));
                self.rows.insert(name.clone(), (layout, rows));
            }
            let rows = self.rows(name).to_vec();
            let sent = self.sent.entry(name.clone()).or_default();
            let layout_same = sent.layout == Some(layout);
            let handle_bytes = (!layout_same).then(|| {
                rows.iter()
                    .flat_map(|e| handles.ensure(*e).to_bytes())
                    .collect()
            });
            let columns = q
                .read
                .iter()
                .map(|c| {
                    let version = store.array(c).map_or(0, ComponentArray::version);
                    let same = layout_same && sent.versions.get(c) == Some(&version);
                    sent.versions.insert(c.clone(), version);
                    ColumnInput {
                        component: c.clone(),
                        data: (!same).then(|| pack_column(store, c, &rows)),
                    }
                })
                .collect();
            sent.layout = Some(layout);
            out.push(QueryInput {
                name: name.clone(),
                rows: u32::try_from(rows.len()).unwrap_or(u32::MAX),
                handles: handle_bytes,
                columns,
            });
        }
        out
    }
}
