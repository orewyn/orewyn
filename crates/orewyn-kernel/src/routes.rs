//! The table of the loaded plugins: who hears each event, the tick among them, which
//! plugins run, which version each of their components has and their spawn rules.
//! Building it also gives the plugins of a lane one inbox. It is built at start and at a
//! reload, so that no tick looks at a plugin that has nothing to do
//! ([ADR-0573](../../../docs/adr/ADR-0573-one-table-says-which-plugin-hears-an-event.md))
//! and no step of the simulation reads the plugins to ask about them
//! ([ADR-1647](../../../docs/adr/ADR-1647-the-steps-ask-one-table-about-plugins.md)).
//!
//! A plugin is its place in the schedule. The table says nothing about a plugin that is
//! paused: the caller looks.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::PluginId;
use orewyn_shared::world::spawning::SpawnRule;

use crate::kernel::events::Catalog;
use crate::kernel::slot::PluginSlot;
use crate::kernel::slot::lane::Lane;
use crate::kernel::store::Store;
use crate::kernel::tick::TICK;
use crate::kernel::tick::beside::Beside;

/// The plugins of one event.
#[derive(Debug, Default, Clone)]
struct Listeners {
    subscribe: Vec<usize>,
    decide: Vec<usize>,
    react: Vec<usize>,
}

/// The table, with every list in the order of the schedule.
#[derive(Debug, Default)]
pub(crate) struct Routes {
    /// By event number.
    events: Vec<Listeners>,
    /// The plugins that hear the tick: they subscribe to [`TICK`] or have a tick system.
    tick: Vec<usize>,
    ids: BTreeMap<String, usize>,
    /// The schema version of each component that a plugin defines.
    components: BTreeMap<String, u32>,
    /// Each spawn rule with its plugin.
    spawns: Vec<(PluginId, SpawnRule)>,
}

impl Routes {
    /// Makes the table, and looks up the components of each plugin's queries.
    pub(crate) fn build(
        catalog: &Catalog,
        slots: &mut [PluginSlot],
        store: &mut Store,
        threads: Option<&Arc<Beside>>,
    ) -> Self {
        let manifests: Vec<_> = slots.iter().map(|s| &*s.manifest).collect();
        let components = crate::kernel::pipeline::components::components(&manifests);
        let mut routes = Self {
            events: vec![Listeners::default(); catalog.all().count()],
            ..Self::default()
        };
        // The plugins of a lane share one inbox, the one that its first plugin has.
        let mut inboxes: BTreeMap<usize, Arc<Lane>> = BTreeMap::new();
        for (i, slot) in slots.iter_mut().enumerate() {
            slot.seat.state().compile(&slot.manifest.queries, store);
            slot.threads = threads.cloned();
            routes.listen(catalog, i, slot);
            if slot.ticks || slot.manifest.events.contains_key(TICK) {
                routes.tick.push(i);
            }
            let lane = components.get(slot.id()).copied().unwrap_or(usize::MAX);
            slot.lane = Arc::clone(
                inboxes
                    .entry(lane)
                    .or_insert_with(|| Arc::clone(&slot.lane)),
            );
            routes.ids.insert(slot.id().to_string(), i);
            routes.declare(slot);
        }
        routes
    }

    fn declare(&mut self, slot: &PluginSlot) {
        for (name, def) in &slot.manifest.components {
            // The first plugin of the schedule that defines a name wins.
            let version = self.components.entry(name.clone());
            version.or_insert(def.version);
        }
        let spawns = slot.manifest.spawns.iter();
        self.spawns
            .extend(spawns.map(|rule| (slot.id().clone(), rule.clone())));
    }

    fn listen(&mut self, catalog: &Catalog, i: usize, slot: &PluginSlot) {
        for event in slot.manifest.events.keys() {
            let Some(number) = catalog.number(event) else {
                continue;
            };
            let (Some(def), Some(to)) = (catalog.get(event), self.events.get_mut(number)) else {
                continue;
            };
            to.subscribe.push(i);
            if slot.decides(def) {
                to.decide.push(i);
            }
            if slot.reacts(def) {
                to.react.push(i);
            }
        }
    }

    fn event(&self, number: usize) -> Option<&Listeners> {
        self.events.get(number)
    }

    /// The plugins that subscribe to an event.
    pub(crate) fn subscribers(&self, number: usize) -> &[usize] {
        self.event(number).map_or(&[], |l| &l.subscribe)
    }

    /// The plugins that decide an event.
    pub(crate) fn decides(&self, number: usize) -> &[usize] {
        self.event(number).map_or(&[], |l| &l.decide)
    }

    /// The plugins that react to an event.
    pub(crate) fn reacts(&self, number: usize) -> &[usize] {
        self.event(number).map_or(&[], |l| &l.react)
    }

    /// The plugins that hear the tick, in the order of the schedule.
    pub(crate) fn tick_listeners(&self) -> &[usize] {
        &self.tick
    }

    /// The schema version of a component that a loaded plugin defines.
    pub(crate) fn component_version(&self, name: &str) -> Option<u32> {
        self.components.get(name).copied()
    }

    /// The spawn rules of the loaded plugins, in the order of the schedule.
    pub(crate) fn spawns(&self) -> &[(PluginId, SpawnRule)] {
        &self.spawns
    }

    /// The place of a plugin in the schedule, by its ID.
    pub(crate) fn slot(&self, id: &str) -> Option<usize> {
        self.ids.get(id).copied()
    }

    /// Whether a plugin subscribes to an event.
    pub(crate) fn heard(&self, catalog: &Catalog, event: &str) -> bool {
        catalog
            .number(event)
            .is_some_and(|number| !self.subscribers(number).is_empty())
    }
}
