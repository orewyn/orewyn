//! Static queries: which rows a plugin sees, packed into columns.

mod rows;

use std::collections::BTreeMap;

use orewyn_contracts::Query;

use crate::kernel::handles::SharedHandles;
use crate::kernel::plugin::{ColumnInput, QueryInput};
use crate::kernel::store::{ComponentArray, ComponentView, EntityId, Store};

pub(crate) use rows::Component;
use rows::{Plan, pack};
pub use rows::{matching_rows, pack_column};

/// What was last sent to one plugin for one query.
#[derive(Debug, Default)]
struct Sent {
    layout: Option<u64>,
    /// The version of each column of `read`.
    versions: Vec<u64>,
}

/// One query of a plugin: its plan, its rows and what the plugin already has.
#[derive(Debug)]
struct Running {
    plan: Plan,
    /// The layout that `rows` is of.
    computed: Option<u64>,
    rows: Vec<EntityId>,
    sent: Sent,
}

impl Running {
    fn pack(&mut self, view: &ComponentView, handles: &SharedHandles) -> QueryInput {
        let layout = view.layout_version();
        if self.computed != Some(layout) {
            self.rows = self.plan.matching(view);
            self.computed = Some(layout);
        }
        let (rows, sent) = (&self.rows, &mut self.sent);
        let layout_same = sent.layout == Some(layout);
        let handle_bytes = (!layout_same).then(|| {
            rows.iter()
                .flat_map(|e| handles.of(*e).to_bytes())
                .collect()
        });
        sent.versions.resize(self.plan.read.len(), 0);
        let columns = self
            .plan
            .read
            .iter()
            .zip(&mut sent.versions)
            .map(|((name, number), last)| {
                let array = view.column(*number);
                let version = array.map_or(0, ComponentArray::version);
                let same = layout_same && *last == version;
                *last = version;
                ColumnInput {
                    component: name.clone(),
                    data: (!same).then(|| array.map_or_else(Vec::new, |a| pack(a, rows))),
                }
            })
            .collect();
        sent.layout = Some(layout);
        QueryInput {
            name: self.plan.name.clone(),
            rows: u32::try_from(rows.len()).unwrap_or(u32::MAX),
            handles: handle_bytes,
            columns,
        }
    }
}

/// The queries of one plugin, in the order of their names.
#[derive(Debug, Default)]
pub struct QueryState {
    queries: Vec<Running>,
}

impl QueryState {
    /// Looks up the components of the queries of a plugin. What was sent stays for a query
    /// that did not change.
    pub fn compile(&mut self, queries: &BTreeMap<String, Query>, store: &mut Store) {
        let mut before = std::mem::take(&mut self.queries);
        self.queries = queries
            .iter()
            .map(|(name, q)| {
                let plan = Plan::new(name, q, store);
                let kept = before.iter().position(|r| r.plan == plan);
                kept.map_or_else(
                    || Running {
                        plan,
                        computed: None,
                        rows: Vec::new(),
                        sent: Sent::default(),
                    },
                    |at| before.swap_remove(at),
                )
            })
            .collect();
    }

    /// Forgets what the plugin has: send everything again. Call it after a trap.
    pub fn reset(&mut self) {
        for q in &mut self.queries {
            q.sent = Sent::default();
        }
    }

    fn find(&self, query: &str) -> Option<&Running> {
        self.queries.iter().find(|r| r.plan.name == query)
    }

    /// The rows of a query this tick, as last computed.
    #[must_use]
    pub fn rows(&self, query: &str) -> &[EntityId] {
        self.find(query).map_or(&[], |r| r.rows.as_slice())
    }

    /// The components that a query may write, and its rows.
    pub(crate) fn granted(&self, query: &str) -> Option<(&[Component], &[EntityId])> {
        self.find(query)
            .map(|r| (r.plan.write.as_slice(), r.rows.as_slice()))
    }

    /// Packs every query. A column is `None` when it is the same as the last one sent.
    pub fn pack(&mut self, view: &ComponentView, handles: &SharedHandles) -> Vec<QueryInput> {
        self.queries
            .iter_mut()
            .map(|q| q.pack(view, handles))
            .collect()
    }
}
