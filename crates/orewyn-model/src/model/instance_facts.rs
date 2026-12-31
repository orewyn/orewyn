//! What the kernel says about the running instance, for plugins to read
//! ([ADR-0380](../../../../docs/adr/ADR-0380-facts-about-the-running-instance.md)).

use std::collections::BTreeMap;

/// The facts that change while the instance runs. The kernel sets them before it runs a
/// tick's plugins, and a view holds them as they stood.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct InstanceFacts {
    /// The average time the last ticks took, in microseconds.
    pub tick_micros: u32,
    /// The player limit.
    pub max_players: u32,
    /// The tick rate.
    pub tick_rate: f32,
    /// Whether the game is frozen.
    pub frozen: bool,
    /// The ticks left of a step.
    pub step_ticks: u32,
    /// The ticks left of a sprint.
    pub sprint_ticks: u32,
    /// Whether the worlds are saved between ticks.
    pub autosave: bool,
    /// The plugins that run, sorted, one ID on each line.
    pub plugins: String,
    /// The plugins that run with their versions, sorted, `id version` on each line.
    pub plugin_versions: String,
    /// Backups, pregeneration and the profiler.
    pub operations: crate::model::operations::Operations,
}

impl InstanceFacts {
    /// Sets the plugins that run: ID to version.
    pub fn set_plugins(&mut self, plugins: &BTreeMap<String, String>) {
        let ids: Vec<&str> = plugins.keys().map(String::as_str).collect();
        let lines: Vec<String> = plugins.iter().map(|(i, v)| format!("{i} {v}")).collect();
        self.plugins = ids.join("\n");
        self.plugin_versions = lines.join("\n");
    }
}
