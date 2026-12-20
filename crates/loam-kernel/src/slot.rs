//! One plugin in the kernel's schedule.

use loam_plugin::{Manifest, PluginId, WorldSelect};

use crate::plugin::PluginInstance;
use crate::query::QueryState;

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

    /// The fields that the plugin declared for an event.
    pub(crate) fn declared(&self, event: &str) -> Vec<String> {
        self.manifest
            .events
            .get(event)
            .map(|e| e.sets.clone())
            .unwrap_or_default()
    }

    /// Whether the plugin subscribes to an event.
    pub(crate) fn subscribes(&self, event: &str) -> bool {
        self.manifest.events.contains_key(event)
    }
}
