//! The lines of the instance's metrics file.

use std::collections::BTreeMap;

use serde::Deserialize;

/// One line of the instance's `--metrics-out` file.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Line {
    /// Wall clock at the end of the line's second.
    pub unix_ms: u64,
    /// Tick durations of that second, in nanoseconds.
    pub tick_ns: Vec<u64>,
    /// Nanoseconds in each step of those ticks.
    #[serde(default)]
    pub steps_ns: BTreeMap<String, u64>,
    /// Living mobs at the end of the second.
    #[serde(default)]
    pub mobs: u64,
    /// Counters, cumulative.
    pub packets_in: u64,
    /// See `packets_in`.
    pub bytes_in: u64,
    /// See `packets_in`.
    pub packets_out: u64,
    /// See `packets_in`.
    pub bytes_out: u64,
    /// See `packets_in`.
    pub allocs: u64,
    /// See `packets_in`.
    pub alloc_bytes: u64,
}

/// Reads the lines of a metrics file; a line that does not parse is skipped.
#[must_use]
pub fn read_lines(text: &str) -> Vec<Line> {
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Milliseconds a tick in each step over `lines`, and in the whole tick as `tick`.
pub(super) fn steps_per_tick(lines: &[&Line]) -> BTreeMap<String, f64> {
    let mut total = BTreeMap::new();
    let mut ticks = 0;
    for line in lines {
        ticks += line.tick_ns.len();
        *total.entry("tick".to_owned()).or_insert(0) += line.tick_ns.iter().sum::<u64>();
        for (step, ns) in &line.steps_ns {
            *total.entry(step.clone()).or_insert(0) += ns;
        }
    }
    let per_tick = |ns: u64| ns as f64 / 1_000_000.0 / ticks.max(1) as f64;
    total
        .into_iter()
        .map(|(step, ns)| (step, per_tick(ns)))
        .collect()
}
