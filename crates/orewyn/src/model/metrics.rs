//! The names of the metrics that an instance serves, in one list. The server
//! renders from it and `cargo xtask docs` documents it, so the two cannot drift
//! ([ADR 0250](../../../docs/adr/0250-one-metrics-source-and-a-prometheus-endpoint.md)).

/// What a metric's value means, in Prometheus terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    /// A total that only grows.
    Counter,
    /// A value that goes up and down.
    Gauge,
    /// Observations counted into buckets.
    Histogram,
}

impl MetricKind {
    /// The word on the `# TYPE` line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Gauge => "gauge",
            Self::Histogram => "histogram",
        }
    }
}

/// One metric.
#[derive(Debug, Clone, Copy)]
pub struct Metric {
    /// The full name.
    pub name: &'static str,
    /// Its kind.
    pub kind: MetricKind,
    /// The label it carries, if any.
    pub label: Option<&'static str>,
    /// What it counts.
    pub help: &'static str,
    /// Whether it is served only by a build with the `metrics` feature.
    pub needs_feature: bool,
}

const fn metric(name: &'static str, kind: MetricKind, help: &'static str) -> Metric {
    Metric {
        name,
        kind,
        label: None,
        help,
        needs_feature: false,
    }
}

const fn per_plugin(name: &'static str, help: &'static str) -> Metric {
    Metric {
        label: Some("plugin"),
        ..metric(name, MetricKind::Counter, help)
    }
}

const fn featured(name: &'static str, help: &'static str) -> Metric {
    Metric {
        needs_feature: true,
        ..metric(name, MetricKind::Counter, help)
    }
}

/// Ticks run.
pub const TICKS: Metric = metric("orewyn_ticks_total", MetricKind::Counter, "Ticks run.");
/// Tick durations.
pub const TICK_DURATION: Metric = metric(
    "orewyn_tick_duration_seconds",
    MetricKind::Histogram,
    "Time the kernel thread spent on each tick.",
);
/// Players online.
pub const PLAYERS: Metric = metric("orewyn_players", MetricKind::Gauge, "Players online.");
/// Chunks in memory.
pub const CHUNKS: Metric = metric(
    "orewyn_chunks_loaded",
    MetricKind::Gauge,
    "Chunks held in memory, over all worlds.",
);
/// Entities in the store.
pub const ENTITIES: Metric = metric(
    "orewyn_entities",
    MetricKind::Gauge,
    "Entities in the kernel's store.",
);
/// Plugins turned off at run time.
pub const PLUGINS_DISABLED: Metric = metric(
    "orewyn_plugins_disabled",
    MetricKind::Gauge,
    "Plugins turned off while running, for example after repeated traps.",
);
/// Saves that failed.
pub const SAVE_FAILURES: Metric = metric(
    "orewyn_save_failures_total",
    MetricKind::Counter,
    "Saves of chunks, players, times and world borders that failed.",
);
/// Free space for the worlds.
pub const DISK_USABLE: Metric = metric(
    "orewyn_disk_usable_bytes",
    MetricKind::Gauge,
    "Usable space on the fullest disk of the worlds that are saved; absent when unknown.",
);
/// Time in plugin calls.
pub const PLUGIN_TIME: Metric = per_plugin(
    "orewyn_plugin_time_seconds_total",
    "Time spent in the tick calls of each plugin, over all its copies. Calls that a plugin makes into another count for the caller.",
);
/// Plugin calls.
pub const PLUGIN_CALLS: Metric = per_plugin(
    "orewyn_plugin_calls_total",
    "Tick calls of each plugin, over all its copies.",
);
/// Frames read.
pub const PACKETS_IN: Metric = featured("orewyn_packets_in_total", "Frames read from clients.");
/// Bytes read.
pub const BYTES_IN: Metric = featured("orewyn_bytes_in_total", "Bytes read from client sockets.");
/// Frames written.
pub const PACKETS_OUT: Metric = featured("orewyn_packets_out_total", "Frames written to clients.");
/// Bytes written.
pub const BYTES_OUT: Metric =
    featured("orewyn_bytes_out_total", "Bytes written to client sockets.");
/// Allocations.
pub const ALLOCATIONS: Metric = featured("orewyn_allocations_total", "Heap allocations.");
/// Allocated bytes.
pub const ALLOCATED_BYTES: Metric =
    featured("orewyn_allocated_bytes_total", "Heap bytes allocated.");

/// Every metric, in the order served.
pub const ALL: &[Metric] = &[
    TICKS,
    TICK_DURATION,
    PLAYERS,
    CHUNKS,
    ENTITIES,
    PLUGINS_DISABLED,
    SAVE_FAILURES,
    DISK_USABLE,
    PLUGIN_TIME,
    PLUGIN_CALLS,
    PACKETS_IN,
    BYTES_IN,
    PACKETS_OUT,
    BYTES_OUT,
    ALLOCATIONS,
    ALLOCATED_BYTES,
];
