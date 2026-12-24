//! A plugin at world scope, before it has any copy.

use crate::plugin::{Scope, WorldSelect};

use crate::kernel::plugin::CopyFactory;

/// A world-scope plugin: the copies are made when worlds load.
pub struct WorldPlugin {
    /// The checked manifest.
    pub manifest: crate::plugin::Manifest,
    /// The worlds where the plugin is enabled.
    pub select: WorldSelect,
    /// Starts one copy.
    pub factory: Box<dyn CopyFactory>,
    /// Whether the plugin still runs.
    pub(crate) on: bool,
    /// World scope (one copy for each world) or region scope (one for each region).
    pub scope: Scope,
}

impl WorldPlugin {
    /// A world-scope plugin that starts on.
    #[must_use]
    pub fn new(
        manifest: crate::plugin::Manifest,
        select: WorldSelect,
        factory: Box<dyn CopyFactory>,
    ) -> Self {
        Self {
            manifest,
            select,
            factory,
            on: true,
            scope: Scope::World,
        }
    }

    /// Makes the plugin a region-scope one: a copy for each region of each
    /// world where it is enabled.
    #[must_use]
    pub const fn at_region(mut self) -> Self {
        self.scope = Scope::Region;
        self
    }
}
