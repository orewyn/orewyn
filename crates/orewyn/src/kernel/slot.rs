//! One plugin in the kernel's schedule.

use std::collections::BTreeMap;

use crate::plugin::{DecisionKind, EventDef, Manifest, PluginId, WorldSelect};

use crate::kernel::events::state::Core;
use crate::kernel::plugin::PluginInstance;
use crate::kernel::query::QueryState;

/// A plugin that the kernel calls each tick.
pub struct PluginSlot {
    /// The checked manifest.
    pub manifest: Manifest,
    /// The running plugin, native or WebAssembly.
    pub instance: Box<dyn PluginInstance>,
    /// What the plugin has been sent.
    pub(crate) state: QueryState,
    /// Traps so far.
    pub(crate) traps: u32,
    /// Whether the plugin still runs.
    pub(crate) on: bool,
    /// The worlds that the plugin sees.
    pub(crate) select: WorldSelect,
}

impl PluginSlot {
    /// A slot for a plugin that starts on.
    #[must_use]
    pub fn new(manifest: Manifest, instance: Box<dyn PluginInstance>) -> Self {
        Self {
            manifest,
            instance,
            state: QueryState::default(),
            traps: 0,
            on: true,
            select: WorldSelect::All,
        }
    }

    /// Limits the plugin to the worlds that match.
    #[must_use]
    pub fn selecting(mut self, select: WorldSelect) -> Self {
        self.select = select;
        self
    }

    /// Whether the plugin is enabled in a world.
    pub(crate) fn sees(&self, world: &str) -> bool {
        self.select.selects(world)
    }

    /// The plugin ID.
    #[must_use]
    pub const fn id(&self) -> &PluginId {
        &self.manifest.id
    }

    /// The kinds that the plugin declared, for each field of an event.
    pub(crate) fn declared_kinds(&self, def: &EventDef) -> BTreeMap<String, Vec<DecisionKind>> {
        self.manifest
            .events
            .get(&def.id)
            .map(|e| e.declared(def))
            .unwrap_or_default()
    }

    /// Whether the plugin gets this event to decide: the event has fields and
    /// the plugin declared decisions, or subscribed without asking to react.
    pub(crate) fn decides(&self, def: &EventDef) -> bool {
        let Some(sub) = self.manifest.events.get(&def.id) else {
            return false;
        };
        if def.fields.is_empty() {
            return false;
        }
        !sub.sets.is_empty() || !sub.decide.is_empty() || !sub.react
    }

    /// Whether the plugin sees the result of this event: it asked to react,
    /// or the event has no field to decide.
    pub(crate) fn reacts(&self, def: &EventDef) -> bool {
        self.manifest
            .events
            .get(&def.id)
            .is_some_and(|sub| sub.react || def.fields.is_empty())
    }

    /// Whether the plugin gets an event: every event with no world, and the events of the
    /// worlds where it is enabled.
    pub(crate) fn sees_event(&self, def: &EventDef, core: &Core) -> bool {
        !def.world || self.sees(&core.world)
    }
}
