//! Keeps the list of critical plugins up to date: after a world loads or unloads, and after the
//! set of plugins changes.

use std::collections::BTreeMap;

use orewyn_contracts::PluginId;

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

    pub(crate) fn work_out_critical(&mut self) {
        let mut provides: BTreeMap<PluginId, String> = BTreeMap::new();
        let mut used: BTreeMap<(PluginId, &str), Vec<&str>> = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            let generator = chunks.providers.generator.as_ref();
            let mobs = chunks.providers.mobs.as_ref();
            let named = [
                ("generates ", generator.and_then(|g| g.plugin())),
                ("runs the mobs of ", mobs.and_then(|m| m.plugin())),
            ];
            for (what, id) in named {
                if let Some(id) = id.and_then(|id| id.parse().ok()) {
                    used.entry((id, what)).or_default().push(world);
                }
            }
        }
        for ((id, what), worlds) in used {
            let why = provides.entry(id).or_default();
            if !why.is_empty() {
                why.push_str("; ");
            }
            why.push_str(what);
            why.push_str(&worlds.join(", "));
        }
        let loaded = self.slots.iter().map(|s| &*s.manifest);
        let critical = orewyn_contracts::critical(&self.graph, loaded, &provides);
        self.stats.set_critical(&critical);
        self.resume_critical(&critical);
        self.worlds.set_critical(critical);
    }
}
