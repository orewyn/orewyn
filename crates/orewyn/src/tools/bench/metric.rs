//! The metrics of a run, their kinds and units.

use serde::{Deserialize, Serialize};

/// What a metric measures; the gate's margin depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A duration. Margin 15% against the baseline.
    Time,
    /// Memory. Margin 15%.
    Memory,
    /// A count that the schedule fixes: packets and bytes. Margin 2%.
    Counter,
    /// Allocations and allocated bytes: they follow the schedule, but timing moves some
    /// (buffers, task wake-ups), so the margin is wider.
    Allocation,
}

/// One metric.
#[derive(Debug, Clone, Copy)]
pub struct Metric {
    /// The name in reports and in `bench/curves.toml`.
    pub name: &'static str,
    /// The kind.
    pub kind: Kind,
    /// The unit.
    pub unit: &'static str,
    /// Whether the gate may fail on it. Metrics that the swarm measures
    /// describe the swarm's view and are reported only.
    pub gated: bool,
}

const fn m(name: &'static str, kind: Kind, unit: &'static str, gated: bool) -> Metric {
    Metric {
        name,
        kind,
        unit,
        gated,
    }
}

/// Every metric of a run.
pub const METRICS: [Metric; 13] = [
    m("tick-median-ms", Kind::Time, "ms", true),
    m("tick-p99-ms", Kind::Time, "ms", true),
    m("cpu-ms-per-tick", Kind::Time, "ms", true),
    m("peak-rss-kib", Kind::Memory, "KiB", true),
    m("packets-in", Kind::Counter, "packets", true),
    m("packets-out", Kind::Counter, "packets", true),
    m("bytes-in", Kind::Counter, "bytes", true),
    m("bytes-out", Kind::Counter, "bytes", true),
    m("allocs", Kind::Allocation, "allocations", true),
    m("alloc-bytes", Kind::Allocation, "bytes", true),
    m("join-latency-ms", Kind::Time, "ms", false),
    m("status-latency-ms", Kind::Time, "ms", false),
    m("mobs", Kind::Counter, "mobs", false),
];

impl Metric {
    /// Whether a rise over the baseline fails the gate. The 99th percentile of a
    /// window of 8 to 30 ticks is its slowest tick or two, which varies by several times between
    /// identical runs; its curve is still checked.
    #[must_use]
    pub fn rise_checked(&self) -> bool {
        self.name != "tick-p99-ms"
    }
}

/// The metric called `name`.
#[must_use]
pub fn find(name: &str) -> Option<&'static Metric> {
    METRICS.iter().find(|m| m.name == name)
}
