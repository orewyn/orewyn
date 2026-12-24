//! A run in which the instance trapped a plugin measures less work than the
//! scenario asks for, so it cannot pass or fail the gate.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Instant;

use orewyn::tools::bench::runner::{Parts, Window, summarize};
use orewyn::tools::bench::swarm::Observed;

/// Why the run with this instance log is invalid.
fn invalid(log: &str) -> Option<String> {
    let now = Instant::now();
    summarize(&Parts {
        scenario: "a:b",
        size: 64,
        observed: &Observed::default(),
        lines: &[],
        samples: &[],
        peak_rss: 0,
        window: Window {
            from: now,
            to: now,
            from_ms: 0,
            to_ms: 0,
            ticks: 1,
        },
        log,
    })
    .invalid
}

#[test]
fn a_run_with_a_trapped_plugin_is_invalid() {
    let log = "WARN orewyn::kernel::traps: the plugin trapped; a new copy runs it plugin=test:a\n";
    let why = invalid(log).unwrap();
    assert!(why.contains("trapped"), "{why}");
}

#[test]
fn a_run_that_only_passed_the_soft_deadline_is_valid() {
    let log = "WARN orewyn::plugin::host::copy: a call passed the soft deadline plugin=test:a\n";
    assert_eq!(invalid(log), None);
}
