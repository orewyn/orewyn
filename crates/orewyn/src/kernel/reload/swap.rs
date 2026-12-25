//! Step 5 of a reload: the swap.

use std::collections::BTreeMap;

use crate::plugin::PluginId;

use super::{Change, StateEntry};
use crate::kernel::plugin::{PluginInstance, ScopeContext};
use crate::kernel::slot::PluginSlot;
use crate::kernel::tick::State;

/// A new copy that waits for the swap.
pub(super) struct Staged {
    pub(super) slot: usize,
    pub(super) prepared: super::Prepared,
    /// Migrated columns, made on copies, that replace the live ones.
    pub(super) columns: Vec<(String, crate::kernel::store::ComponentArray)>,
    /// Components that the new version no longer defines.
    pub(super) dropped: Vec<String>,
}

/// The state of a removed copy: plugin, world, region, version, entries.
pub(super) type Parked = (PluginId, String, u64, String, Vec<StateEntry>);

/// The states that wait for a copy: by plugin, world and region, with their version.
type Kept = BTreeMap<(PluginId, String, u64), (String, Vec<StateEntry>)>;

/// Gives a new copy the state that an earlier run saved. A copy at instance scope has no
/// world: `world` is empty.
fn unpark(parked: &mut Kept, id: &PluginId, world: &str, instance: &mut dyn PluginInstance) {
    if let Some((from, entries)) = parked.remove(&(id.clone(), world.to_owned(), 0))
        && let Err(e) = instance.restore_state(&from, entries)
    {
        tracing::warn!(
            plugin.id = %id,
            minecraft.world.id = (!world.is_empty()).then_some(world),
            exception.message = %e,
            "the saved state of the earlier run was not restored"
        );
    }
}

impl State {
    /// Step 5: the new copies, manifests and plugins go live.
    // complexity: 25, from before the limit (#1446)
    pub(super) fn swap(&mut self, changes: Vec<Change>, staged: Vec<Staged>, parked: Vec<Parked>) {
        let mut manifests = BTreeMap::new();
        for c in &changes {
            if let Change::Replace { manifest, .. } = c {
                manifests.insert(manifest.id.clone(), manifest.clone());
            }
        }
        for s in staged {
            for (name, array) in s.columns {
                self.store.replace_array(&name, array);
            }
            for name in &s.dropped {
                self.store.drop_component(name);
            }
            if let Some(slot) = self.slots.get_mut(s.slot) {
                slot.instance.commit(s.prepared);
                if let Some(m) = manifests.get(slot.id()) {
                    slot.manifest = m.clone();
                }
                slot.state.reset();
                slot.on = true;
                slot.traps = 0;
            }
        }
        for (id, world, region, from, entries) in parked {
            self.parked.insert((id, world, region), (from, entries));
        }
        self.forget_edits(&changes);
        for change in changes {
            match change {
                Change::Replace {
                    manifest, factory, ..
                } => {
                    self.diagnostics.trap_totals.remove(&manifest.id);
                    if let Some(wp) = self
                        .world_plugins
                        .iter_mut()
                        .find(|w| w.manifest.id == manifest.id)
                    {
                        wp.manifest = manifest;
                        wp.on = true;
                        if let Some(f) = factory {
                            wp.factory = f;
                        }
                    }
                }
                Change::Remove(id) => {
                    self.remove_plugin(&id);
                    self.worlds.drop_timers(|(p, _)| p == id.as_str());
                    self.drop_chunk_tickets_of(id.as_str());
                }
                Change::Rescope { id, slot, world } => {
                    // The timers of the old scope have no copy. Those that the new
                    // instance-scope copy set in its start stay.
                    let instance = slot.is_some();
                    self.worlds
                        .drop_timers(|(p, w)| p == id.as_str() && w.is_empty() != instance);
                    self.remove_plugin(&id);
                    self.add_plugin(&id, slot, world);
                }
                Change::Add { id, slot, world } => self.add_plugin(&id, slot, world),
            }
        }
    }

    fn remove_plugin(&mut self, id: &PluginId) {
        self.slots.retain_mut(|s| {
            let gone = s.id() == id;
            if gone {
                s.instance.disabled();
            }
            !gone
        });
        self.world_plugins.retain(|w| &w.manifest.id != id);
        self.registry.remove_plugin(id.as_str());
        self.drop_npcs(id.as_str());
        self.worlds.drop_placeholders(id.as_str());
        self.tracking.drop_plugin(id.as_str());
        self.drop_links(id.as_str());
        self.drop_packs(id.as_str());
        self.drop_fakes(id.as_str());
        self.drop_entities_of(id.as_str());
        self.diagnostics.trap_totals.remove(id);
        tracing::info!(plugin.id = %id, "plugin removed by a reload");
    }

    fn add_plugin(
        &mut self,
        id: &PluginId,
        slot: Option<PluginSlot>,
        world: Option<crate::kernel::world_plugin::WorldPlugin>,
    ) {
        if let Some(mut slot) = slot {
            unpark(&mut self.parked, id, "", slot.instance.as_mut());
            let at = self
                .slots
                .partition_point(|s| (s.id(), s.world.as_deref()) < (id, None));
            self.slots.insert(at, slot);
        }
        if let Some(wp) = world {
            self.world_plugins.push(wp);
            for w in self.worlds.list() {
                self.start_world_copy(id, &w);
            }
        }
        tracing::info!(plugin.id = %id, "plugin added by a reload");
    }

    /// Starts the copy of one world-scope plugin in one loaded world.
    fn start_world_copy(&mut self, id: &PluginId, world: &str) {
        let Some(wp) = self
            .world_plugins
            .iter()
            .find(|w| &w.manifest.id == id && w.scope == crate::plugin::Scope::World)
        else {
            return;
        };
        if !wp.select.selects(world) {
            return;
        }
        let context = ScopeContext {
            scope: crate::plugin::Scope::World,
            world: world.to_owned(),
            handle: self.handles.ensure_world(world),
            region: None,
        };
        match wp.factory.start(&context) {
            Ok(mut instance) => {
                unpark(&mut self.parked, id, world, instance.as_mut());
                let mut slot = PluginSlot::new(wp.manifest.clone(), instance);
                slot.world = Some(world.to_owned());
                slot.select = crate::plugin::WorldSelect::Patterns(vec![world.to_owned()]);
                let at = self
                    .slots
                    .partition_point(|s| (s.id(), s.world.as_deref()) < (id, Some(world)));
                self.slots.insert(at, slot);
            }
            Err(e) => {
                tracing::error!(
                    plugin.id = %id,
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the copy did not start"
                );
            }
        }
    }

    /// What the swap changes outside the plugins: the graph, the event
    /// catalog, the contract groups, the bands and the rank list.
    pub(super) fn after_swap(
        &mut self,
        graph: crate::plugin::Resolved,
        events: crate::kernel::EventSettings,
    ) {
        self.graph = graph;
        let manifests: Vec<&crate::plugin::Manifest> = self
            .slots
            .iter()
            .map(|s| &s.manifest)
            .chain(self.world_plugins.iter().map(|w| &w.manifest))
            .collect();
        self.catalog = std::sync::Arc::new(crate::kernel::events::Catalog::build(
            manifests.iter().copied(),
        ));
        self.components = crate::kernel::pipeline::components::components(&manifests);
        for m in &manifests {
            crate::kernel::component_defs::define_all(&mut self.store, m);
        }
        self.rank = events
            .rank
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
            .collect();
        self.bands = events.bands;
        self.max_child_depth = events.max_child_depth;
        self.publish_plugins();
    }
}

impl State {
    /// The new code edits the loot tables and recipes and adds its advancements again, without
    /// what the old code did.
    fn forget_edits(&mut self, changes: &[Change]) {
        let loot = self.worlds.loot_book();
        let advancements = self.worlds.advancement_book();
        for change in changes {
            let id = match change {
                Change::Replace { manifest, .. } => &manifest.id,
                Change::Remove(id) | Change::Rescope { id, .. } | Change::Add { id, .. } => id,
            };
            if let Some(book) = &loot {
                book.forget(id.as_str());
            }
            if let Some(edits) = &self.inventories.data.edits {
                edits.forget(id.as_str());
            }
            if let Some(book) = &advancements {
                book.forget(id.as_str());
            }
        }
        self.data_load = true;
    }
}
