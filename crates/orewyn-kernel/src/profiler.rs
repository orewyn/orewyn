//! The plugin profiler: what each plugin costs between `profiler start` and `profiler stop`.
//! While it is off, a plugin call costs one check more.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orewyn_contracts::PluginId;
use orewyn_contracts::contracts::Handle;

use crate::kernel::slot::PluginSlot;
use crate::model::operations::{Profile, ProfileRow};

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
    /// Whether a plugin is paused or has events from its pause to get. A tick without one
    /// looks at no plugin for it.
    pub pausing: bool,
    /// The ticks of the latest traps of each critical plugin.
    pub recent_traps: BTreeMap<PluginId, std::collections::VecDeque<u64>>,
    /// The last tick in which each plugin left a needed answer out.
    pub unanswered: BTreeMap<PluginId, u64>,
    /// When each player was last told that anvil text was not checked.
    pub told_unchecked: BTreeMap<Handle, u64>,
    /// The last tick in which a player still waited for each plugin's permissions.
    pub unset_permissions: BTreeMap<String, u64>,
    /// The run of `profiler`, if one is on.
    pub profiler: Option<Profiler>,
    /// The report of the last run that ended.
    pub profile: Option<Arc<Profile>>,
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

    /// One row for each plugin, the one that took the most time first. Memory is what the
    /// plugin's copies hold now; traps are those of this run.
    pub(crate) fn report(mut self, tick: u64, slots: &mut [PluginSlot]) -> Profile {
        let mut memory: BTreeMap<PluginId, u64> = BTreeMap::new();
        for slot in slots {
            let bytes = memory.entry(slot.id().clone()).or_default();
            *bytes = bytes.saturating_add(slot.memory_bytes());
            self.costs.entry(slot.id().clone()).or_default();
        }
        let ticks = self.ticks(tick);
        let mut costs: Vec<(PluginId, Cost)> = self.costs.into_iter().collect();
        // Stable, so plugins of equal time stay in the order of their IDs.
        costs.sort_by_key(|(_, cost)| std::cmp::Reverse(cost.total));
        let micros = |d: Duration| u64::try_from(d.as_micros()).unwrap_or(u64::MAX);
        let rows = costs.into_iter().map(|(id, cost)| ProfileRow {
            memory_bytes: memory.get(&id).copied().unwrap_or(0),
            plugin: id.to_string(),
            total_micros: micros(cost.total),
            longest_micros: micros(cost.longest),
            calls: cost.calls,
            traps: cost.traps,
        });
        Profile {
            ticks,
            rows: rows.collect(),
        }
    }
}
