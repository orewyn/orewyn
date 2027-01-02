//! Trap counting, pausing and resuming.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use orewyn_contracts::PluginId;

use crate::kernel::slot::port::PluginCall;
use crate::kernel::tick::State;
use crate::kernel::trap_pause;
use crate::kernel::worlds::TabChange;

/// The time in which `traps-before-pause` traps of a critical plugin are
/// reported: 10 minutes of ticks.
const WINDOW: u64 = 10 * 60 * 20;
/// Ticks between two looks at what keeps failing.
const EACH: u64 = 20;

impl State {
    /// Applies a change of the tab list, unless its plugin was removed in the meantime.
    pub(crate) fn apply_tab(&mut self, plugin: &str, change: TabChange) {
        if self.plugin_runs(plugin) {
            self.tracking.tab.apply(plugin, change);
        }
    }

    /// Whether the plugin is in the schedule, paused or not. What a plugin asked in the
    /// tick that removed it must not stay: nothing would take it away again.
    pub(crate) fn plugin_runs(&self, plugin: &str) -> bool {
        self.routes.slot(plugin).is_some()
    }

    /// Counts the traps of each plugin. Too many pause it, unless it is critical
    /// ([ADR-0592](../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md),
    /// [ADR-0663](../../../docs/adr/ADR-0663-a-plugin-that-keeps-trapping-is-paused.md)).
    pub(crate) fn settle_traps(&mut self) {
        if self
            .trapped
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            self.count_traps();
        }
        if self.tick.is_multiple_of(EACH) {
            self.publish_failing();
            if self.diagnostics.pausing {
                self.publish_paused();
            }
        }
    }

    fn count_traps(&mut self) {
        let limit = self.cfg.traps_before_pause;
        let critical = self.worlds.critical();
        let tick = self.tick;
        let mut paused = false;
        for slot in &mut self.slots {
            if slot.revive() {
                slot.seat.state().reset();
            }
            let Some((n, why)) = slot.take_traps() else {
                // A call runs: look again in the next tick.
                self.trapped
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                continue;
            };
            if n == 0 {
                continue;
            }
            let id = slot.manifest.id.clone();
            if let Some(why) = why {
                self.stats.note_trap(id.to_string(), why);
            }
            let total = self.diagnostics.trap_totals.entry(id.clone()).or_default();
            *total = total.saturating_add(n);
            slot.traps = *total;
            slot.seat.state().reset();
            if let Some(profiler) = &mut self.diagnostics.profiler {
                profiler.trapped(&id, n);
            }
            tracing::warn!(
                plugin.id = %id,
                plugin.traps = *total,
                minecraft.operation.limit = limit,
                "the plugin trapped; a new copy runs it"
            );
            // A plugin that chat waits for is never paused: its lines would wait too.
            if slot.holds_chat() {
            } else if critical.contains_key(&id)
                || slot.manifest.has_required_check()
                || slot.manifest.sets_permissions()
            {
                let recent = self.diagnostics.recent_traps.entry(id.clone()).or_default();
                note_kept_trap(recent, &id, n, limit, tick);
            } else if slot.pause.trapped(tick, n, limit) {
                slot.set_paused(true);
                paused = true;
                let why = format!("{} traps", slot.traps);
                tracing::error!(
                    target: "orewyn::alert",
                    {
                        plugin.id = %id,
                        exception.message = %why,
                        minecraft.operation.duration = Duration::from_millis(slot.pause.left(tick) * 50).as_secs_f64(),
                    },
                    "plugin paused"
                );
                self.stats.note_pause(id.to_string(), why);
            }
        }
        if paused {
            self.diagnostics.pausing = true;
            self.publish_paused();
        }
    }

    /// Ends the pauses whose time is over, and gives each plugin that runs again what
    /// waited for it.
    pub(crate) fn resume_paused(&mut self) {
        self.release_held_chat();
        if !self.diagnostics.pausing {
            return;
        }
        let tick = self.tick;
        let mut ended = false;
        let mut waiting = Vec::new();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.pause.end_when_due(tick) {
                slot.set_paused(false);
                tracing::info!(plugin.id = %slot.manifest.id, "plugin resumed");
                ended = true;
            }
            if slot.pause.is_paused() {
                if let Some(inbox) = self.inboxes.get_mut(slot.manifest.id.as_str()) {
                    inbox.truncate(trap_pause::QUEUE);
                }
            } else if let Some(held) = slot.pause.release() {
                waiting.push((i, held));
            }
        }
        self.diagnostics.pausing = self.slots.iter().any(|s| s.pause.holds());
        // The last look also drops a plugin that a reload removed while it was paused.
        if ended || !self.diagnostics.pausing {
            self.publish_paused();
        }
        for (i, (reactions, events)) in waiting {
            let result = self.call_with(i, PluginCall::Tick, |input| {
                input.react = reactions;
                input.events = events;
            });
            let raised = self.accept(i, result.unwrap_or_default());
            self.defer_raised(raised);
        }
    }

    /// Ends the pause of every plugin that is critical now.
    pub(crate) fn resume_critical(&mut self, critical: &BTreeMap<PluginId, String>) {
        let mut ended = false;
        for slot in &mut self.slots {
            if slot.pause.is_paused() && critical.contains_key(&slot.manifest.id) {
                slot.pause.forgive();
                slot.set_paused(false);
                tracing::info!(plugin.id = %slot.manifest.id, "plugin resumed");
                ended = true;
            }
        }
        if ended {
            self.publish_paused();
        }
    }

    /// Tells the status which plugins are paused, and for how long.
    fn publish_paused(&self) {
        let paused = self.slots.iter().filter(|s| s.pause.is_paused()).map(|s| {
            let seconds = s.pause.left(self.tick).div_ceil(20);
            let why = format!("{} traps; paused for {seconds} s more", s.traps);
            (s.id().to_string(), why)
        });
        self.stats.set_paused(paused.collect());
        // Without the time left, so that the management clients hear of a pause once.
        let paused = self.slots.iter().filter(|s| s.pause.is_paused());
        let paused = paused.map(|s| (s.id().to_string(), format!("{} traps", s.traps)));
        self.commands.access.pause_plugins(paused.collect());
    }

    /// Tells the status which plugins run but keep failing.
    fn publish_failing(&mut self) {
        let (limit, tick) = (self.cfg.traps_before_pause as usize, self.tick);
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
