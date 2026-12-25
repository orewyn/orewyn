//! Scope changes of a reload: the state of the old copies goes to the new
//! copy that owns each key
//! ([ADR 0078](../../../../docs/adr/0078-routing-state-on-a-scope-change.md)).

use crate::plugin::{PluginId, Scope};

use super::route::{Owner, route};
use super::swap::Parked;
use crate::kernel::tick::State;
use crate::kernel::world_plugin::WorldPlugin;

impl State {
    /// Saves every copy of `id`, routes the entries to the new copies and
    /// parks them; the swap restores each parked list into its new copy.
    ///
    /// # Errors
    ///
    /// A save hook that failed, or an instance-key entry that no new copy can take.
    pub(super) fn route_state(
        &mut self,
        id: &PluginId,
        to_instance: bool,
        world: Option<&WorldPlugin>,
        parked: &mut Vec<Parked>,
    ) -> Result<(), String> {
        let mut entries = Vec::new();
        let mut from = String::new();
        for i in self.copies_of(id) {
            let (version, label) = self.describe(i);
            from = version;
            let Some(slot) = self.slots.get_mut(i) else {
                continue;
            };
            match slot.instance.save_state() {
                Ok(Some(e)) => entries.extend(e),
                Ok(None) => {}
                Err(e) => return Err(format!("{id}{label}: the save hook failed: {e}")),
            }
        }
        let owners: Vec<Owner> = if to_instance {
            vec![Owner {
                scope: Scope::Instance,
                world: String::new(),
                sections: std::collections::BTreeSet::default(),
            }]
        } else {
            let selected = |w: &str| world.is_some_and(|p| p.select.selects(w));
            self.worlds
                .list()
                .into_iter()
                .filter(|w| selected(w))
                .map(|w| Owner {
                    scope: Scope::World,
                    world: w,
                    sections: std::collections::BTreeSet::default(),
                })
                .collect()
        };
        let routed = route(entries, &owners);
        if !routed.refused.is_empty() {
            return Err(format!(
                "{id} has {} state entries of the instance, and a world copy cannot take them; \
                 keep it at instance scope or clear its state first",
                routed.refused.len()
            ));
        }
        if !routed.dropped.is_empty() {
            tracing::warn!(
                plugin.id = %id,
                minecraft.operation.dropped = routed.dropped.len(),
                "state of worlds that no longer have a copy is dropped"
            );
        }
        for (owner, list) in owners.iter().zip(routed.per_copy) {
            if !list.is_empty() {
                parked.push((id.clone(), owner.world.clone(), 0, from.clone(), list));
            }
        }
        Ok(())
    }
}
