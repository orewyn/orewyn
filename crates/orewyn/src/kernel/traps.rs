//! Trap counting and disabling.

use std::collections::{BTreeMap, VecDeque};

use crate::plugin::PluginId;

use crate::kernel::tick::State;
use crate::kernel::worlds::TabChange;

/// The time in which `traps-before-disable` traps of a critical plugin are
/// reported: 10 minutes of ticks.
const WINDOW: u64 = 10 * 60 * 20;
/// Ticks between two looks at what keeps failing.
const EACH: u64 = 20;

impl State {
    /// Applies a change of the tab list, unless its plugin was turned off in the meantime.
    pub(crate) fn apply_tab(&mut self, plugin: &str, change: TabChange) {
        if self.plugin_runs(plugin) {
            self.tracking.tab.apply(plugin, change);
        }
    }

    /// Whether the plugin is on. What a plugin asked in the tick that stopped it
    /// must not stay: nothing would take it away again.
    pub(crate) fn plugin_runs(&self, plugin: &str) -> bool {
        let slot = self.routes.slot(plugin).and_then(|i| self.slots.get(i));
        slot.is_some_and(|s| s.on)
    }

    /// Counts the traps of each plugin. Too many turn it off, unless it is critical
    /// ([ADR-0592](../../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md)).
    pub(crate) fn settle_traps(&mut self) {
        if !self
            .trapped
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            return;
        }
        let limit = self.cfg.traps_before_disable;
        let mut off: Vec<PluginId> = Vec::new();
        let kept = self.worlds.critical();
        let tick = self.tick;
        for slot in self.slots.iter_mut().filter(|s| s.on) {
            if slot.instance.revive() {
                slot.state.reset();
            }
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
                tracing::warn!(
                    plugin.id = %id,
                    plugin.traps = *total,
                    minecraft.operation.limit = limit,
                    "the plugin trapped; a new copy runs it"
                );
                let due = *total >= limit;
                if kept.contains_key(&id) {
                    let recent = self.diagnostics.recent_traps.entry(id.clone()).or_default();
                    note_kept_trap(recent, &id, n, limit, tick);
                } else if due && !off.contains(&id) {
                    off.push(id);
                }
            }
        }
        for id in off {
            self.disable(&id);
        }
        if tick.is_multiple_of(EACH) {
            self.publish_failing();
        }
    }

    /// Tells the status which plugins run but keep failing.
    fn publish_failing(&mut self) {
        let (limit, tick) = (self.cfg.traps_before_disable as usize, self.tick);
        let mut failing: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, recent) in &mut self.diagnostics.recent_traps {
            recent.retain(|at| at + WINDOW > tick);
            if recent.len() >= limit {
                let why = format!("{limit} traps or more in 10 minutes");
                failing.entry(id.to_string()).or_default().push(why);
            }
        }
        for (world, chunks) in &mut self.chunks {
            if let Some((plugin, n)) = chunks.failing() {
                let why = format!("{n} chunks of {world} keep failing");
                failing.entry(plugin).or_default().push(why);
            }
        }
        let failing = failing.into_iter().map(|(p, why)| (p, why.join("; ")));
        self.stats.set_failing(failing.collect());
    }

    /// Turns a plugin off, and every plugin that cannot run without it.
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
            if !was_on {
                continue;
            }
            self.registry.remove_plugin(gone.as_str());
            self.drop_npcs(gone.as_str());
            self.worlds.drop_placeholders(gone.as_str());
            self.worlds.drop_views(gone.as_str());
            self.tracking.drop_plugin(gone.as_str());
            self.drop_links(gone.as_str());
            self.drop_packs(gone.as_str());
            self.drop_fakes(gone.as_str());
            self.drop_entities_of(gone.as_str());
            self.worlds.drop_timers(|p| p == gone.as_str());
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
        self.work_out_critical();
    }
}

/// Keeps the latest traps of a critical plugin, and raises an alert when there are `limit` of
/// them within the window.
fn note_kept_trap(recent: &mut VecDeque<u64>, id: &PluginId, n: u32, limit: u32, tick: u64) {
    recent.retain(|at| at + WINDOW > tick);
    let before = recent.len();
    recent.extend(std::iter::repeat_n(tick, n.min(limit) as usize));
    while recent.len() > limit as usize {
        recent.pop_front();
    }
    if before < limit as usize && recent.len() == limit as usize {
        tracing::error!(
            target: "orewyn::alert",
            { plugin.id = %id, minecraft.operation.limit = limit },
            "a critical plugin keeps trapping; it stays on"
        );
    }
}
