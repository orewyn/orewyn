//! Write columns: check them against the query, apply them once.

use std::collections::BTreeMap;

use crate::plugin::Manifest;

use crate::kernel::plugin::WriteColumn;
use crate::kernel::store::{ComponentArray, EntityId, Store};

/// A write that passed the checks, ready to apply.
#[derive(Debug)]
pub struct Checked {
    component: String,
    rows: Vec<EntityId>,
    data: Vec<u8>,
}

/// Why a write was refused.
fn refusal(
    manifest: &Manifest,
    store: &Store,
    rows: &BTreeMap<String, &[EntityId]>,
    w: &WriteColumn,
) -> Option<String> {
    let Some(query) = manifest.queries.get(&w.query) else {
        return Some(format!("no query `{}`", w.query));
    };
    if !query.write.contains(&w.component) {
        return Some(format!(
            "query `{}` has no write grant for {}",
            w.query, w.component
        ));
    }
    let size = store.array(&w.component).map_or(0, ComponentArray::size);
    let n = rows.get(w.query.as_str()).map_or(0, |r| r.len());
    (w.data.len() != n.saturating_mul(size)).then(|| {
        format!(
            "{} bytes for {n} rows of {size}, in {}",
            w.data.len(),
            w.component
        )
    })
}

/// Checks the writes of one plugin. A refused write is logged and dropped.
pub fn check(
    manifest: &Manifest,
    world: Option<&str>,
    store: &Store,
    rows: &BTreeMap<String, &[EntityId]>,
    writes: Vec<WriteColumn>,
) -> Vec<Checked> {
    let mut out = Vec::new();
    for w in writes {
        if let Some(why) = refusal(manifest, store, rows, &w) {
            tracing::warn!(
                plugin.id = %manifest.id,
                minecraft.world.id = %world.unwrap_or(""),
                exception.message = %why,
                "write refused"
            );
            continue;
        }
        out.push(Checked {
            rows: rows
                .get(w.query.as_str())
                .map(|r| r.to_vec())
                .unwrap_or_default(),
            component: w.component,
            data: w.data,
        });
    }
    out
}

/// Applies the checked writes of every plugin, in plugin-ID order. A row
/// for an entity that is gone is skipped.
pub fn apply(store: &mut Store, writes: &[Vec<Checked>]) {
    for list in writes {
        for w in list {
            let size = store.array(&w.component).map_or(0, ComponentArray::size);
            if size == 0 {
                continue;
            }
            for (entity, row) in w.rows.iter().zip(w.data.chunks_exact(size)) {
                if store.exists(*entity) {
                    let _ = store.set(*entity, &w.component, row);
                }
            }
        }
    }
}
