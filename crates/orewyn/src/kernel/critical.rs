//! Keeps the list of critical plugins up to date: after a world loads or unloads, and after the
//! set of plugins changes.

use std::collections::BTreeMap;

use crate::plugin::PluginId;

use crate::kernel::reload::Change;
use crate::kernel::tick::State;

impl State {
    /// The set was checked off the tick thread: a world that loaded since may use a plugin
    /// that the set removes.
    pub(crate) fn still_unused(&self, changes: &[Change]) -> Result<(), String> {
        let critical = self.worlds.critical();
        let used = changes
            .iter()
            .find(|c| matches!(c, Change::Remove(id) if critical.contains_key(id)));
        match used {
            Some(c) => Err(format!("a world uses {} now; it is not removed", c.id())),
            None => Ok(()),
        }
    }

    pub(crate) fn work_out_critical(&self) {
        let mut provides: BTreeMap<PluginId, String> = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            let generator = chunks.providers.generator.as_ref();
            let Some(id) = generator.and_then(|g| g.plugin()?.parse().ok()) else {
                continue;
            };
            let why = provides.entry(id).or_default();
            let start = if why.is_empty() { "generates " } else { ", " };
            why.push_str(start);
            why.push_str(world);
        }
        let on = self.slots.iter().filter(|s| s.on).map(|s| &s.manifest);
        let critical = crate::plugin::critical(&self.graph, on, &provides);
        self.stats.set_critical(&critical);
        self.worlds.set_critical(critical);
    }
}
