//! Step 5 of a reload: the swap.

use orewyn_contracts::logs;
use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::PluginId;

use super::Change;
use crate::kernel::slot::PluginSlot;
use crate::kernel::tick::State;

/// A new instance that waits for the swap.
pub(super) struct Staged {
    pub(super) slot: usize,
    pub(super) prepared: super::Prepared,
    /// Migrated columns, made on copies, that replace the live ones.
    pub(super) columns: Vec<(String, crate::kernel::store::ComponentArray)>,
    /// Components that the new version no longer defines.
    pub(super) dropped: Vec<String>,
}

/// The state of a removed plugin: its ID, the version that saved and the state.
pub(super) type Parked = (PluginId, String, Vec<u8>);

/// Gives a new instance the state that an earlier run saved.
fn unpark(
    parked: &mut BTreeMap<PluginId, (String, Vec<u8>)>,
    id: &PluginId,
    slot: &mut PluginSlot,
) {
    if let Some((from, state)) = parked.remove(id)
        && let Err(e) = slot.restore_state(&from, state)
    {
        tracing::warn!(
            plugin.id = %id,
            exception.message = %logs::cut(e),
            "the saved state of the earlier run was not restored"
        );
    }
}

impl State {
    /// Step 5: the new instances, manifests and plugins go live.
    pub(super) fn swap(&mut self, changes: Vec<Change>, staged: Vec<Staged>, parked: Vec<Parked>) {
        let mut manifests = BTreeMap::new();
        for c in &changes {
            if let Change::Replace { manifest, .. } = c {
                manifests.insert(manifest.id.clone(), Arc::clone(manifest));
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
                slot.commit(s.prepared);
                if let Some(m) = manifests.get(slot.id()) {
                    slot.manifest = Arc::clone(m);
                }
                slot.seat.state().reset();
                slot.pause.forgive();
                slot.set_paused(false);
                slot.traps = 0;
            }
        }
        for (id, from, state) in parked {
            self.parked.insert(id, (from, state));
        }
        self.forget_edits(&changes);
        let permitting = self.permission_plugins();
        for change in changes {
            match change {
                Change::Replace { manifest, .. } => {
                    self.diagnostics.trap_totals.remove(&manifest.id);
                    self.diagnostics.recent_traps.remove(&manifest.id);
                    self.diagnostics.unanswered.remove(&manifest.id);
                }
                Change::Remove(id) => {
                    self.remove_plugin(&id);
                    self.worlds.drop_timers(|p| p == id.as_str());
                    self.drop_chunk_tickets_of(id.as_str());
                }
                Change::Restart(slot) => {
                    self.remove_plugin(&slot.id().clone());
                    self.add_plugin(slot);
                }
                Change::Add(slot) => self.add_plugin(slot),
            }
        }
        self.settle_permission_plugins(&permitting);
    }

    fn remove_plugin(&mut self, id: &PluginId) {
        self.slots.retain_mut(|s| {
            let gone = s.id() == id;
            if gone {
                s.stop();
            }
            !gone
        });
        self.registry.remove_plugin(id.as_str());
        self.drop_npcs(id.as_str());
        self.worlds.drop_placeholders(id.as_str());
        self.worlds.drop_views(id.as_str());
        self.tracking.drop_plugin(id.as_str());
        self.drop_profiles(id.as_str());
        self.charts.drop_plugin(id.as_str());
        self.drop_links(id.as_str());
        self.drop_chat_words(id.as_str());
        self.drop_packs(id.as_str());
        self.drop_fakes(id.as_str());
        self.drop_views_of(id.as_str());
        self.drop_entities_of(id.as_str());
        self.drop_listeners_of(id.as_str());
        self.diagnostics.trap_totals.remove(id);
        self.diagnostics.recent_traps.remove(id);
        self.diagnostics.unanswered.remove(id);
        tracing::info!(plugin.id = %id, "plugin removed by a reload");
    }

    fn add_plugin(&mut self, mut slot: PluginSlot) {
        let id = slot.id().clone();
        unpark(&mut self.parked, &id, &mut slot);
        let at = self.slots.partition_point(|s| s.id() < &id);
        self.slots.insert(at, slot);
        tracing::info!(plugin.id = %id, "plugin added by a reload");
    }

    /// What the swap changes outside the plugins: the graph, the event
    /// catalog, the contract groups, the bands and the rank list.
    pub(super) fn after_swap(
        &mut self,
        graph: orewyn_contracts::Resolved,
        events: crate::kernel::EventSettings,
    ) {
        self.graph = graph;
        let manifests: Vec<&orewyn_contracts::Manifest> =
            self.slots.iter().map(|s| &*s.manifest).collect();
        self.catalog = Arc::new(crate::kernel::events::Catalog::build(
            manifests.iter().copied(),
        ));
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
        self.route();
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
            let id = change.id();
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
