//! Write columns: check them against the query, apply them once.

use orewyn_contracts::PluginId;
use orewyn_contracts::logs::{self, Quote};

use crate::kernel::plugin::WriteColumn;
use crate::kernel::query::QueryState;
use crate::kernel::store::{ComponentArray, EntityId, Store};

/// A write that passed the checks, ready to apply.
#[derive(Debug)]
pub struct Checked {
    component: usize,
    rows: Vec<EntityId>,
    data: Vec<u8>,
}

/// Looks up the names of a write, or says why it is refused.
fn resolve(store: &Store, state: &QueryState, w: WriteColumn) -> Result<Checked, String> {
    let Some((grants, rows)) = state.granted(&w.query) else {
        return Err(format!("no query `{}`", w.query));
    };
    let Some(&(_, component)) = grants.iter().find(|(name, _)| *name == w.component) else {
        return Err(format!(
            "query `{}` has no write grant for {}",
            w.query, w.component
        ));
    };
    let size = store.column(component).map_or(0, ComponentArray::size);
    if w.data.len() != rows.len().saturating_mul(size) {
        return Err(format!(
            "{} bytes for {} rows of {size}, in {}",
            w.data.len(),
            rows.len(),
            w.component
        ));
    }
    Ok(Checked {
        component,
        rows: rows.to_vec(),
        data: w.data,
    })
}

/// Checks the writes of one plugin. A refused write is logged and dropped.
pub(crate) fn check(
    plugin: &PluginId,
    store: &Store,
    state: &QueryState,
    writes: Vec<WriteColumn>,
) -> Vec<Checked> {
    let checked = writes.into_iter().filter_map(|w| {
        resolve(store, state, w)
            .map_err(|why| {
                if let Some(why) = logs::quote(plugin, Quote::Refusal, why) {
                    tracing::warn!(plugin.id = %plugin, exception.message = %why, "write refused");
                }
            })
            .ok()
    });
    checked.collect()
}

/// Applies the checked writes of every plugin, in plugin-ID order. A row
/// for an entity that is gone is skipped.
pub fn apply(store: &mut Store, writes: &[Vec<Checked>]) {
    for list in writes {
        for w in list {
            let size = store.column(w.component).map_or(0, ComponentArray::size);
            if size == 0 {
                continue;
            }
            for (entity, row) in w.rows.iter().zip(w.data.chunks_exact(size)) {
                if store.exists(*entity) {
                    let _ = store.set_column(*entity, w.component, row);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
