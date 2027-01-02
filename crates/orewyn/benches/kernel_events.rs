//! Benchmarks of the event pipeline, with native plugins so that the numbers
//! are the cost of the pipeline and not of WebAssembly. Run with
//! `cargo bench -p orewyn-kernel --bench events`.
//!
//! - Cost of one ping against the number of subscribed handlers (1, 10, 100).
//! - Cost of `resolve` against the number of decisions on one field (1, 100, 10,000).
//! - The inspector on and off.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    dead_code,
    clippy::panic,
    clippy::unchecked_time_subtraction,
    reason = "a benchmark prints"
)]

#[path = "../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;

use std::alloc::System;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

use common::{manifest, on_ping, op, ping, plugin, start_full};
use orewyn::kernel::events::Origin;
use orewyn::kernel::events::inspector::InspectorSettings;
use orewyn::kernel::events::resolve::{Decided, Defaults, resolve};
use orewyn::kernel::events::wire::{Datum, Decision, Modifier, Op};
use orewyn::kernel::{EventSettings, PluginSlot, TickOutput};
use orewyn::model::WorldSet;
use orewyn::plugin::{Band, host_events};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

/// Counts what a ping allocates, its caller's part too.
#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const PINGS: usize = 2_000;

fn handler(n: usize) -> PluginSlot {
    let m = "[events.\"orewyn:status/ping\"]\ndecide = { max = [\"modify\"] }\n";
    plugin(manifest(&format!("b:h{n}"), m), |input| {
        Ok(TickOutput {
            decided: on_ping(input, || vec![op("max", Op::Modify(Modifier::Plus(1.0)))]),
            ..TickOutput::default()
        })
    })
    .0
}

/// Nanoseconds of kernel time and allocations per ping, with `n` handlers.
fn per_ping(n: usize, inspector: InspectorSettings) -> (f64, f64) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async {
        let settings = EventSettings {
            inspector,
            ..EventSettings::default()
        };
        let run = start_full(
            (0..n).map(handler).collect(),
            WorldSet::default(),
            3,
            settings,
        );
        for _ in 0..3 {
            black_box(ping(&run.link).await);
        }
        let before = run.kernel.stats().busy();
        let region = Region::new(ALLOC);
        let mut left = PINGS;
        while left > 0 {
            let burst = left.min(50);
            let calls: Vec<_> = (0..burst).map(|_| ping(&run.link)).collect();
            // Polled together, so that a burst is in one tick.
            black_box(futures_util::future::join_all(calls).await);
            left -= burst;
        }
        let busy = run.kernel.stats().busy() - before;
        let made = region.change();
        run.kernel.shutdown();
        (
            busy.as_nanos() as f64 / PINGS as f64,
            (made.allocations + made.reallocations) as f64 / PINGS as f64,
        )
    })
}

fn resolve_cost(def: &orewyn::plugin::EventDef, decisions: usize) -> f64 {
    let decided: Vec<Decided> = (0..decisions)
        .map(|i| Decided {
            origin: Origin {
                band: Band::Gameplay,
                rank: 0,
                plugin: format!("b:p{i}").parse().unwrap(),
            },
            decision: Decision {
                field: "max".to_owned(),
                op: Op::Modify(Modifier::Plus(1.0)),
            },
        })
        .collect();
    let defaults = Defaults {
        one: BTreeMap::from([("max".into(), Datum::Int(20))]),
        many: BTreeMap::new(),
    };
    let runs = (200_000 / decisions).max(5);
    let started = Instant::now();
    for _ in 0..runs {
        black_box(resolve(def, &decided, &BTreeMap::new(), &defaults));
    }
    started.elapsed().as_nanos() as f64 / runs as f64
}

fn main() {
    println!("kernel time per ping, {PINGS} pings in bursts of 50:");
    for n in [1, 10, 100] {
        let (ns, allocations) = per_ping(n, InspectorSettings::default());
        println!("  {n:>3} handlers: {ns:>10.0} ns, {allocations:>8.1} allocations");
    }
    let def = host_events()
        .iter()
        .find(|e| e.id == "orewyn:status/ping")
        .unwrap();
    println!("resolve of one field:");
    for n in [1, 100, 10_000] {
        println!("  {n:>6} decisions: {:>12.0} ns", resolve_cost(def, n));
    }
    let (off, _) = per_ping(10, InspectorSettings::default());
    let path =
        std::env::temp_dir().join(format!("orewyn-bench-events-{}.jsonl", std::process::id()));
    let (on, _) = per_ping(
        10,
        InspectorSettings {
            enabled: true,
            path: path.clone(),
            max_mib: 512,
        },
    );
    let _ = std::fs::remove_file(path);
    println!(
        "inspector, 10 handlers: off {off:.0} ns, on {on:.0} ns per ping ({:+.1} %)",
        (on / off - 1.0) * 100.0
    );
}
