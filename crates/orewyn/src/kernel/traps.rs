//! Trap counting and disabling.

use crate::plugin::PluginId;

use crate::kernel::tick::State;
use crate::kernel::worlds::TabChange;

impl State {
    /// Applies a change of the tab list, unless its plugin was turned off in the meantime.
    pub(crate) fn apply_tab(&mut self, plugin: &str, change: TabChange) {
        if self.plugin_runs(plugin) {
            self.tracking.tab.apply(plugin, change);
        }
    }

    /// Whether a copy of the plugin is on. What a plugin asked in the tick that stopped it
    /// must not stay: nothing would take it away again.
    pub(crate) fn plugin_runs(&self, plugin: &str) -> bool {
        let runs = |id: &PluginId| id.as_str() == plugin;
        let slot = self.slots.iter().any(|s| s.on && runs(&s.manifest.id));
        slot || self
            .world_plugins
            .iter()
            .any(|w| w.on && runs(&w.manifest.id))
    }

    /// Counts traps over all copies of a plugin, and turns the plugin off
    /// everywhere after too many.
    pub(crate) fn settle_traps(&mut self) {
        let limit = self.cfg.traps_before_disable;
        let mut off: Vec<PluginId> = Vec::new();
        for slot in self.slots.iter_mut().filter(|s| s.on) {
            let n = slot.instance.take_traps();
            if n > 0 {
                let id = slot.manifest.id.clone();
                let total = self.diagnostics.trap_totals.entry(id.clone()).or_default();
                *total = total.saturating_add(n);
                slot.traps = *total;
                slot.state.reset();
                if let Some(profiler) = &mut self.diagnostics.profiler {
                    profiler.trapped(&id, n);
                }
                let world = slot.world.clone().unwrap_or_default();
                tracing::warn!(
                    plugin.id = %id,
                    minecraft.world.id = %world,
                    plugin.traps = *total,
                    minecraft.operation.limit = limit,
                    "the plugin trapped; a new copy runs it"
                );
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
            self.worlds.drop_placeholders(gone.as_str());
            self.tracking.drop_plugin(gone.as_str());
            self.drop_links(gone.as_str());
            self.drop_packs(gone.as_str());
            self.drop_fakes(gone.as_str());
            self.drop_entities_of(gone.as_str());
            self.worlds.drop_timers(|(p, _)| p == gone.as_str());
            self.drop_chunk_tickets_of(gone.as_str());
            let total = self.diagnostics.trap_totals.get(id).copied().unwrap_or(0);
            let why = if &gone == id {
                format!(
                    "{total} traps, the limit is {}",
                    self.cfg.traps_before_disable
                )
            } else {
                format!("it needs {id}, which was disabled")
            };
            tracing::error!(
                target: "orewyn::alert",
                { plugin.id = %gone, exception.message = %why },
                "plugin disabled"
            );
            self.stats.disabled(gone.to_string(), why);
            self.publish_running();
        }
    }
}
