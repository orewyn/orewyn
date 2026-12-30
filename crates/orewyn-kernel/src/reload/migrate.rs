//! Component migrations of a reload: the rows of a component whose version
//! goes up are copied, migrated by the new code and kept for the swap
//! ([ADR-0064](../../../../docs/adr/ADR-0064-migrations-on-column-copies.md)).

use orewyn_contracts::{Manifest, visible};
use std::sync::Arc;

use super::Prepared;
use super::apply::Clock;
use crate::kernel::store::ComponentArray;
use crate::kernel::tick::State;

/// The columns that a migration made, and the components that the new version drops.
pub(super) type Migrated = (Vec<(String, ComponentArray)>, Vec<String>);

impl State {
    /// Migrates the components of the plugin in slot `at` to the layouts of
    /// `new`, on copies of the columns. The live columns do not change.
    pub(super) fn migrate_columns(
        &mut self,
        at: usize,
        new: &Manifest,
        mut prepared: Prepared,
        clock: &mut Clock,
    ) -> Result<(Prepared, Migrated), String> {
        let Some(old) = self.slots.get(at).map(|s| Arc::clone(&s.manifest)) else {
            return Ok((prepared, (Vec::new(), Vec::new())));
        };
        let mut columns = Vec::new();
        for (name, def) in &new.components {
            let Some(was) = old.components.get(name) else {
                continue;
            };
            if def.version <= was.version {
                continue;
            }
            let (ids, rows, data) = self.store.array(name).map_or_else(
                || (Vec::new(), 0, Vec::new()),
                |a| (a.ids().to_vec(), a.ids().len(), a.data().to_vec()),
            );
            let shown = visible(name);
            let count = u32::try_from(rows).map_err(|_| format!("{shown} has too many rows"))?;
            let Some(slot) = self.slots.get_mut(at) else {
                continue;
            };
            let (back, out) = clock
                .step(format!("{}: migrate {shown}", new.id), || {
                    slot.migrate(prepared, name, was.version, count, data)
                })
                .map_err(|e| format!("the migration of {shown} failed: {e}"))?;
            prepared = back;
            let size = def.size as usize;
            if out.len() != rows.saturating_mul(size) {
                return Err(format!(
                    "the migration of {shown} returned {} bytes for {rows} rows of {size}",
                    out.len()
                ));
            }
            clock.check()?;
            columns.push((name.clone(), ComponentArray::from_parts(size, ids, out)));
        }
        let dropped = old
            .components
            .keys()
            .filter(|n| !new.components.contains_key(*n))
            .cloned()
            .collect();
        Ok((prepared, (columns, dropped)))
    }
}
