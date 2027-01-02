//! What the kernel says about the running instance, for plugins to read
//! ([ADR-0380](../../../../docs/adr/ADR-0380-facts-about-the-running-instance.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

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
    pub plugins: Arc<str>,
    /// The plugins that run with their versions, sorted, `id version` on each line.
    pub plugin_versions: Arc<str>,
    /// Backups, pregeneration and the profiler.
    pub operations: crate::model::operations::Operations,
}

impl InstanceFacts {
    /// Sets the plugins that run: ID to version.
    pub fn set_plugins(&mut self, plugins: &BTreeMap<String, String>) {
        let ids: Vec<&str> = plugins.keys().map(String::as_str).collect();
        let lines: Vec<String> = plugins.iter().map(|(i, v)| format!("{i} {v}")).collect();
        self.plugins = ids.join("\n").into();
        self.plugin_versions = lines.join("\n").into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tick copies the facts while a view holds them: the copy must not grow with the
    /// number of plugins.
    #[test]
    fn a_copy_of_the_facts_shares_the_list_of_plugins() {
        let mut facts = InstanceFacts::default();
        facts.set_plugins(&BTreeMap::from([("t:a".to_owned(), "1.0.0".to_owned())]));
        let copy = facts.clone();
        assert!(Arc::ptr_eq(&facts.plugins, &copy.plugins));
        assert!(Arc::ptr_eq(&facts.plugin_versions, &copy.plugin_versions));
        assert_eq!(&*copy.plugin_versions, "t:a 1.0.0");
    }
}
