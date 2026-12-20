//! A plugin at world scope, before it has any copy.

use loam_plugin::WorldSelect;

use crate::plugin::CopyFactory;

/// A world-scope plugin: the copies are made when worlds load.
pub struct WorldPlugin {
    /// The checked manifest.
    pub manifest: loam_plugin::Manifest,
    /// The worlds where the plugin is enabled.
    pub select: WorldSelect,
    /// Starts one copy.
    pub factory: Box<dyn CopyFactory>,
    /// Whether the plugin still runs.
    pub(crate) on: bool,
}

impl WorldPlugin {
    /// A world-scope plugin that starts on.
    #[must_use]
    pub fn new(
        manifest: loam_plugin::Manifest,
        select: WorldSelect,
        factory: Box<dyn CopyFactory>,
    ) -> Self {
        Self {
            manifest,
            select,
            factory,
            on: true,
        }
    }
}
