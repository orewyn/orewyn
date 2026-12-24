//! Trap counting and disabling.

use crate::plugin::PluginId;

use crate::kernel::tick::State;

impl State {
    /// Counts traps over all copies of a plugin, and turns the plugin off
    /// everywhere after too many.
    pub(crate) fn settle_traps(&mut self) {
        let limit = self.cfg.traps_before_disable;
        let mut off: Vec<PluginId> = Vec::new();
        for slot in self.slots.iter_mut().filter(|s| s.on) {
            let n = slot.instance.take_traps();
            if n > 0 {
                let id = slot.manifest.id.clone();
                let total = self.trap_totals.entry(id.clone()).or_default();
                *total = total.saturating_add(n);
                slot.traps = *total;
                slot.state.reset();
                let world = slot.world.clone().unwrap_or_default();
                tracing::warn!(plugin = %id, %world, traps = *total, limit, "the plugin trapped; a new copy runs it");
                if *total >= limit && !off.contains(&id) {
                    off.push(id);
                }
            }
        }
        for id in off {
            self.disable(&id);
        }
    }

    /// Turns a plugin off in every world, and every plugin that cannot run without it.
    fn disable(&mut self, id: &PluginId) {
        for gone in self.graph.disabling(id) {
            let mut was_on = false;
            for slot in self
                .slots
                .iter_mut()
                .filter(|s| s.manifest.id == gone && s.on)
            {
                slot.on = false;
                slot.instance.disabled();
                was_on = true;
            }
            for wp in self
                .world_plugins
                .iter_mut()
                .filter(|w| w.manifest.id == gone && w.on)
            {
                wp.on = false;
                was_on = true;
            }
            if !was_on {
                continue;
            }
            self.registry.remove_plugin(gone.as_str());
            self.drop_npcs(gone.as_str());
            self.drop_links(gone.as_str());
            self.drop_entities_of(gone.as_str());
            self.worlds.drop_timers(|(p, _)| p == gone.as_str());
            let total = self.trap_totals.get(id).copied().unwrap_or(0);
            let why = if &gone == id {
                format!(
                    "{total} traps, the limit is {}",
                    self.cfg.traps_before_disable
                )
            } else {
                format!("it needs {id}, which was disabled")
            };
            tracing::error!(target: "orewyn::alert", plugin = %gone, "plugin disabled: {why}");
            self.stats.disabled(gone.to_string(), why);
            self.publish_running();
        }
    }
}
