//! The Prometheus text format, version 0.0.4.

use std::fmt::Write as _;

use orewyn_kernel::{KernelStats, TICK_BUCKETS_NS};
use orewyn_model::metrics::{self as names, Metric};

use super::AllocStats;

fn head(out: &mut String, m: Metric) {
    let _ = writeln!(out, "# HELP {} {}", m.name, m.help);
    let _ = writeln!(out, "# TYPE {} {}", m.name, m.kind.name());
}

fn value(out: &mut String, m: Metric, v: impl std::fmt::Display) {
    head(out, m);
    let _ = writeln!(out, "{} {v}", m.name);
}

fn seconds(ns: u64) -> f64 {
    std::time::Duration::from_nanos(ns).as_secs_f64()
}

/// The whole answer of the endpoint.
pub(super) fn render(stats: &KernelStats, alloc: AllocStats) -> String {
    let mut out = String::new();
    value(&mut out, names::TICKS, stats.ticks());
    tick_durations(&mut out, stats);
    let gauges = stats.gauges();
    value(&mut out, names::PLAYERS, gauges.players);
    value(&mut out, names::CHUNKS, gauges.chunks);
    value(&mut out, names::ENTITIES, gauges.entities);
    value(
        &mut out,
        names::PLUGINS_DISABLED,
        stats.disabled_plugins().len(),
    );
    value(&mut out, names::SAVE_FAILURES, stats.saves().failures());
    if let Some(usable) = stats.saves().usable_space() {
        value(&mut out, names::DISK_USABLE, usable);
    }
    let plugins = stats.plugin_time();
    head(&mut out, names::PLUGIN_TIME);
    for (id, t) in &plugins {
        let name = names::PLUGIN_TIME.name;
        let _ = writeln!(out, "{name}{{plugin=\"{id}\"}} {}", seconds(t.ns));
    }
    head(&mut out, names::PLUGIN_CALLS);
    for (id, t) in &plugins {
        let name = names::PLUGIN_CALLS.name;
        let _ = writeln!(out, "{name}{{plugin=\"{id}\"}} {}", t.calls);
    }
    if cfg!(feature = "metrics") {
        let net = orewyn_net::counters::snapshot();
        let (allocations, bytes) = alloc();
        value(&mut out, names::PACKETS_IN, net.packets_in);
        value(&mut out, names::BYTES_IN, net.bytes_in);
        value(&mut out, names::PACKETS_OUT, net.packets_out);
        value(&mut out, names::BYTES_OUT, net.bytes_out);
        value(&mut out, names::ALLOCATIONS, allocations);
        value(&mut out, names::ALLOCATED_BYTES, bytes);
    }
    out
}

fn tick_durations(out: &mut String, stats: &KernelStats) {
    head(out, names::TICK_DURATION);
    let name = names::TICK_DURATION.name;
    // The count is read first: a tick that ends while this runs must not make
    // a bucket larger than the count.
    let buckets = stats.tick_buckets();
    let mut total = 0;
    for (le, n) in TICK_BUCKETS_NS.iter().zip(buckets) {
        total += n;
        let _ = writeln!(out, "{name}_bucket{{le=\"{}\"}} {total}", seconds(*le));
    }
    let count = stats.timed_ticks().max(total);
    let _ = writeln!(out, "{name}_bucket{{le=\"+Inf\"}} {count}");
    let _ = writeln!(out, "{name}_sum {}", stats.busy().as_secs_f64());
    let _ = writeln!(out, "{name}_count {count}");
}
