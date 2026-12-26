//! The plugin profiler: what each plugin costs between `profiler start` and `profiler stop`.
//! While it is off, a plugin call costs one check more.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::plugin::PluginId;

use crate::kernel::slot::PluginSlot;

/// What one plugin's calls cost in a run.
#[derive(Debug, Default, Clone, Copy)]
struct Cost {
    calls: u64,
    total: Duration,
    longest: Duration,
    traps: u32,
}

/// What the kernel keeps to tell an admin how its plugins behave.
#[derive(Default)]
pub(crate) struct Diagnostics {
    /// Traps of each plugin over all its copies, since it was loaded.
    pub trap_totals: BTreeMap<PluginId, u32>,
    /// The ticks of the latest traps of each critical plugin.
    pub recent_traps: BTreeMap<PluginId, std::collections::VecDeque<u64>>,
    /// The run of `profiler`, if one is on.
    pub profiler: Option<Profiler>,
}

/// A run of the profiler.
///
/// `ponytail:` only the tick calls of the plugins are timed, and only live copies count for
/// memory: not saves and region hooks, calls from another thread (a world generator) or the
/// spare copies that serve them. A contract call is part of its caller's time. Upgrade path:
/// measure in the host's cell and spares.
pub(crate) struct Profiler {
    started: u64,
    costs: BTreeMap<PluginId, Cost>,
}

impl Profiler {
    pub(crate) fn new(tick: u64) -> Self {
        Self {
            started: tick,
            costs: BTreeMap::new(),
        }
    }

    pub(crate) fn record(&mut self, plugin: &PluginId, took: Duration) {
        let cost = self.costs.entry(plugin.clone()).or_default();
        cost.calls = cost.calls.saturating_add(1);
        cost.total = cost.total.saturating_add(took);
        cost.longest = cost.longest.max(took);
    }

    /// Counted as they happen: a reload forgets a plugin's total.
    pub(crate) fn trapped(&mut self, plugin: &PluginId, traps: u32) {
        let cost = self.costs.entry(plugin.clone()).or_default();
        cost.traps = cost.traps.saturating_add(traps);
    }

    /// The ticks since the start.
    pub(crate) const fn ticks(&self, now: u64) -> u64 {
        now.saturating_sub(self.started)
    }

    /// A heading and one line for each plugin, the one that took the most time first.
    /// Memory is what the plugin's copies hold now; traps are those of this run.
    pub(crate) fn report(mut self, slots: &mut [PluginSlot]) -> Vec<String> {
        let mut memory: BTreeMap<PluginId, u64> = BTreeMap::new();
        for slot in slots {
            let bytes = memory.entry(slot.id().clone()).or_default();
            *bytes = bytes.saturating_add(slot.instance.memory_bytes());
            self.costs.entry(slot.id().clone()).or_default();
        }
        let mut rows: Vec<(PluginId, Cost)> = self.costs.into_iter().collect();
        // Stable, so plugins of equal time stay in the order of their IDs.
        rows.sort_by_key(|(_, cost)| std::cmp::Reverse(cost.total));
        let width = rows.iter().map(|(id, _)| id.as_str().len()).max();
        let width = width.unwrap_or(0).max("plugin".len());
        let head = format!(
            "{:width$} {:>10} {:>8} {:>8} {:>7} {:>10} {:>5}",
            "plugin", "time ms", "avg ms", "max ms", "calls", "memory KiB", "traps"
        );
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let lines = rows.into_iter().map(|(id, cost)| {
            let average =
                ms(cost.total) / u32::try_from(cost.calls.max(1)).map_or(f64::MAX, f64::from);
            format!(
                "{:width$} {:>10.3} {average:>8.3} {:>8.3} {:>7} {:>10} {:>5}",
                id.as_str(),
                ms(cost.total),
                ms(cost.longest),
                cost.calls,
                memory.get(&id).copied().unwrap_or(0) / 1024,
                cost.traps,
            )
        });
        std::iter::once(head).chain(lines).collect()
    }
}
