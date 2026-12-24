//! One plugin in the kernel's schedule.

use std::collections::BTreeMap;

use crate::model::RegionKey;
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
    /// What the copy has been sent.
    pub(crate) state: QueryState,
    /// Traps so far.
    pub(crate) traps: u32,
    /// Whether the plugin still runs.
    pub(crate) on: bool,
    /// The world of this copy; `None` at instance scope.
    pub(crate) world: Option<String>,
    /// The region of this copy; `None` below region scope.
    pub(crate) region: Option<RegionKey>,
    /// The worlds that the plugin sees. A world copy sees its own.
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
            world: None,
            region: None,
            select: WorldSelect::All,
        }
    }

    /// Limits an instance-scope plugin to the worlds that match.
    #[must_use]
    pub fn selecting(mut self, select: WorldSelect) -> Self {
        self.select = select;
        self
    }

    /// Whether this copy sees a world: its own, or any selected world.
    pub(crate) fn sees(&self, world: &str) -> bool {
        self.world
            .as_deref()
            .map_or_else(|| self.select.selects(world), |w| w == world)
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

    /// Whether this copy gets an event: an event with no world reaches
    /// instance-scope copies only, an event of a world reaches the copies of
    /// that world, and a region copy gets the events of its region only.
    pub(crate) fn sees_event(&self, def: &EventDef, core: &Core) -> bool {
        if !def.world {
            return self.world.is_none();
        }
        match self.region {
            Some(r) => self.world.as_deref() == Some(core.world.as_str()) && core.region == Some(r),
            None => self.sees(&core.world),
        }
    }
}
