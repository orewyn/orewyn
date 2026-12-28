//! The settings of the event pipeline.

use std::collections::BTreeMap;

use orewyn_contracts::{Band, PluginId};

use crate::kernel::events::inspector::InspectorSettings;

/// The settings of the event pipeline.
#[derive(Debug, Clone)]
pub struct EventSettings {
    /// `events.max-child-depth`: the depth of a chain of child events, and
    /// the generations of events raised in React for one tick.
    pub max_child_depth: u32,
    /// `events.rank`: the order that breaks ties inside one band. The first wins.
    pub rank: Vec<PluginId>,
    /// Plugins that the config moved to another band.
    pub bands: BTreeMap<PluginId, Band>,
    /// The inspector.
    pub inspector: InspectorSettings,
}

impl Default for EventSettings {
    fn default() -> Self {
        Self {
            max_child_depth: 16,
            rank: Vec::new(),
            bands: BTreeMap::new(),
            inspector: InspectorSettings::default(),
        }
    }
}
