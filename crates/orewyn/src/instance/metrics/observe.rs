//! What is read when somebody collects: the counters that the kernel, the
//! network and the process keep anyway.

use std::sync::Arc;
use std::time::Duration;

use opentelemetry::KeyValue;
use opentelemetry::metrics::{AsyncInstrumentBuilder, Meter, ObservableCounter};

use super::process as proc;
use crate::kernel::KernelStats;
use crate::telemetry::metrics::{self as names, Metric};

/// A count of now, such as the players online.
pub(super) fn count(meter: &Meter, m: Metric, read: impl Fn() -> usize + Send + Sync + 'static) {
    let _ = meter
        .i64_observable_up_down_counter(m.name)
        .with_unit(m.unit)
        .with_description(m.about)
        .with_callback(move |to| to.observe(signed(read()), &[]))
        .build();
}

fn signed(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn total(meter: &Meter, m: Metric) -> AsyncInstrumentBuilder<'_, ObservableCounter<u64>, u64> {
    meter
        .u64_observable_counter(m.name)
        .with_unit(m.unit)
        .with_description(m.about)
}

fn seconds(meter: &Meter, m: Metric) -> AsyncInstrumentBuilder<'_, ObservableCounter<f64>, f64> {
    meter
        .f64_observable_counter(m.name)
        .with_unit(m.unit)
        .with_description(m.about)
}

/// What a kernel with worlds counts: what is in them, and their saves.
pub(super) fn worlds(meter: &Meter, stats: &Arc<KernelStats>) {
    let gauges = |read: fn(crate::kernel::Gauges) -> u64| {
        let stats = Arc::clone(stats);
        move || usize::try_from(read(stats.gauges())).unwrap_or(usize::MAX)
    };
    count(meter, names::PLAYERS, gauges(|g| g.players));
    count(meter, names::CHUNKS, gauges(|g| g.chunks));
    count(meter, names::ENTITIES, gauges(|g| g.entities));
    let saves = Arc::clone(stats);
    let _ = total(meter, names::SAVE_FAILURES)
        .with_callback(move |to| to.observe(saves.saves().failures(), &[]))
        .build();
    let disk = Arc::clone(stats);
    let _ = meter
        .u64_observable_gauge(names::STORAGE_AVAILABLE.name)
        .with_unit(names::STORAGE_AVAILABLE.unit)
        .with_description(names::STORAGE_AVAILABLE.about)
        .with_callback(move |to| {
            if let Some(usable) = disk.saves().usable_space() {
                to.observe(usable, &[]);
            }
        })
        .build();
}

/// What the plugins cost.
pub(super) fn plugins(meter: &Meter, stats: &Arc<KernelStats>) {
    let counted = Arc::clone(stats);
    let _ = meter
        .i64_observable_up_down_counter(names::PLUGINS.name)
        .with_unit(names::PLUGINS.unit)
        .with_description(names::PLUGINS.about)
        .with_callback(move |to| {
            for (state, n) in [
                ("running", counted.plugins().len()),
                ("disabled", counted.disabled_plugins().len()),
                ("failing", counted.failing_plugins().len()),
            ] {
                to.observe(signed(n), &[KeyValue::new("plugin.state", state)]);
            }
        })
        .build();
    let time = Arc::clone(stats);
    let _ = seconds(meter, names::PLUGIN_TIME)
        .with_callback(move |to| {
            for (id, t) in time.plugin_time() {
                let took = Duration::from_nanos(t.ns).as_secs_f64();
                to.observe(took, &[KeyValue::new("plugin.id", id)]);
            }
        })
        .build();
    let calls = Arc::clone(stats);
    let _ = total(meter, names::PLUGIN_CALLS)
        .with_callback(move |to| {
            for (id, t) in calls.plugin_time() {
                to.observe(t.calls, &[KeyValue::new("plugin.id", id)]);
            }
        })
        .build();
}

/// What the whole process uses, whichever instance it is.
pub(super) fn process(meter: &Meter) {
    let direction = |name| [KeyValue::new("network.io.direction", name)];
    let _ = total(meter, names::NETWORK_IO)
        .with_callback(move |to| {
            let net = crate::net::counters::snapshot();
            to.observe(net.bytes_in, &direction("receive"));
            to.observe(net.bytes_out, &direction("transmit"));
        })
        .build();
    let _ = total(meter, names::NETWORK_PACKETS)
        .with_callback(move |to| {
            let net = crate::net::counters::snapshot();
            to.observe(net.packets_in, &direction("receive"));
            to.observe(net.packets_out, &direction("transmit"));
        })
        .build();
    if proc::memory().is_some() {
        count(meter, names::MEMORY, || proc::memory().unwrap_or_default());
        let _ = seconds(meter, names::CPU_TIME)
            .with_callback(|to| {
                for (mode, time) in proc::cpu_time() {
                    to.observe(time.as_secs_f64(), &[KeyValue::new("cpu.mode", mode)]);
                }
            })
            .build();
    }
    if cfg!(feature = "metrics") {
        let _ = total(meter, names::ALLOCATIONS)
            .with_callback(|to| to.observe(super::alloc_stats()().0, &[]))
            .build();
        let _ = total(meter, names::ALLOCATED)
            .with_callback(|to| to.observe(super::alloc_stats()().1, &[]))
            .build();
    }
}
