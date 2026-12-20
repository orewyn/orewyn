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
    /// A count that the schedule fixes. Margin 2%.
    Counter,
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
pub const METRICS: [Metric; 12] = [
    m("tick-median-ms", Kind::Time, "ms", true),
    m("tick-p99-ms", Kind::Time, "ms", true),
    m("cpu-ms-per-tick", Kind::Time, "ms", true),
    m("peak-rss-kib", Kind::Memory, "KiB", true),
    m("packets-in", Kind::Counter, "packets", true),
    m("packets-out", Kind::Counter, "packets", true),
    m("bytes-in", Kind::Counter, "bytes", true),
    m("bytes-out", Kind::Counter, "bytes", true),
    m("allocs", Kind::Counter, "allocations", true),
    m("alloc-bytes", Kind::Counter, "bytes", true),
    m("join-latency-ms", Kind::Time, "ms", false),
    m("status-latency-ms", Kind::Time, "ms", false),
];

/// The metric called `name`.
#[must_use]
pub fn find(name: &str) -> Option<&'static Metric> {
    METRICS.iter().find(|m| m.name == name)
}
