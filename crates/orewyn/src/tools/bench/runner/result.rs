//! The result of one run: the swarm's view and the instance's metrics.

use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::watch::Sample;
use crate::tools::bench::swarm::{Observed, quantile};

/// One line of the instance's `--metrics-out` file.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Line {
    /// Wall clock at the end of the line's second.
    pub unix_ms: u64,
    /// Tick durations of that second, in nanoseconds.
    pub tick_ns: Vec<u64>,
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

/// The measured window of a run, in the clocks of both sides.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    /// Start, monotonic.
    pub from: Instant,
    /// End, monotonic.
    pub to: Instant,
    /// Start, wall clock, in milliseconds.
    pub from_ms: u64,
    /// End, wall clock, in milliseconds.
    pub to_ms: u64,
    /// Ticks in the window.
    pub ticks: u32,
}

/// What a run produced.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunResult {
    /// The scenario.
    pub scenario: String,
    /// The size.
    pub size: u64,
    /// The hash of the schedule that ran.
    pub schedule_hash: u64,
    /// The metrics by name (see [`crate::tools::bench::metric::METRICS`]).
    pub metrics: BTreeMap<String, f64>,
    /// Why the run is invalid, if it is.
    pub invalid: Option<String>,
    /// Packets that failed the codec check.
    pub codec_failures: Vec<String>,
    /// Players in the schedule.
    pub players: usize,
    /// Players that reached play.
    pub reached_play: usize,
    /// Joins that were refused or failed.
    pub refused: usize,
    /// Players the instance disconnected.
    pub disconnected: usize,
    /// Status responses received.
    pub status_ok: usize,
    /// Status requests that failed.
    pub status_failed: usize,
    /// Times the instance logged that the status queue was full.
    pub queue_full: usize,
    /// Median schedule slip, in milliseconds.
    pub median_slip_ms: f64,
    /// 99th percentile of the schedule slip, in milliseconds.
    pub p99_slip_ms: f64,
}

/// The wall clock now, in milliseconds since the epoch.
#[must_use]
pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

/// Reads the lines of a metrics file; a line that does not parse is skipped.
#[must_use]
pub fn read_lines(text: &str) -> Vec<Line> {
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn ms(ns: f64) -> f64 {
    ns / 1_000_000.0
}

fn millis(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The lines that lie inside the window; those that overlap it when fewer than two do.
fn window_lines<'a>(lines: &'a [Line], w: &Window) -> Vec<&'a Line> {
    let inside = |l: &&Line| l.unix_ms.saturating_sub(1000) >= w.from_ms && l.unix_ms <= w.to_ms;
    let mut chosen: Vec<&Line> = lines.iter().filter(inside).collect();
    if chosen.len() < 2 {
        chosen = lines
            .iter()
            .filter(|l| l.unix_ms > w.from_ms && l.unix_ms.saturating_sub(1000) < w.to_ms)
            .collect();
    }
    chosen
}

/// The median number of mobs alive in the lines.
fn median_mobs(lines: &[&Line]) -> u64 {
    let mut mobs: Vec<u64> = lines.iter().map(|l| l.mobs).collect();
    mobs.sort_unstable();
    mobs.get(mobs.len() / 2).copied().unwrap_or(0)
}

/// The CPU time used between the two instants, from the samples.
fn cpu_between(samples: &[Sample], from: Instant, to: Instant) -> f64 {
    let at = |t: Instant| {
        samples
            .iter()
            .min_by_key(|s| if s.at > t { s.at - t } else { t - s.at })
            .map_or(0, |s| s.cpu_ms)
    };
    at(to).saturating_sub(at(from)) as f64
}

/// Everything a run needs to turn into a result.
pub struct Parts<'a> {
    /// The scenario ID.
    pub scenario: &'a str,
    /// The size.
    pub size: u64,
    /// What the swarm saw.
    pub observed: &'a Observed,
    /// The instance's metrics file.
    pub lines: &'a [Line],
    /// Samples of the process.
    pub samples: &'a [Sample],
    /// Peak resident memory, bytes.
    pub peak_rss: u64,
    /// The measured window.
    pub window: Window,
    /// The instance's log.
    pub log: &'a str,
}

/// A trapped call does no work, a plugin that traps often is disabled, and a copy that
/// did not start does nothing: the run then looks cheaper than it is. The texts are the
/// warnings that `orewyn-kernel` logs.
fn lost_work(log: &str) -> Option<String> {
    if log.contains("the plugin trapped") {
        return Some(
            "the instance trapped a plugin (the hard deadline or memory limit), so the run \
             measured less work than the scenario"
                .to_owned(),
        );
    }
    log.contains("the copy did not start").then(|| {
        "a copy of a plugin did not start, so the run measured less work than the scenario"
            .to_owned()
    })
}

/// Puts the pieces of a run together.
#[must_use]
pub fn summarize(p: &Parts<'_>) -> RunResult {
    let o = p.observed;
    let lines = window_lines(p.lines, &p.window);
    let ticks: Vec<Duration> = lines
        .iter()
        .flat_map(|l| l.tick_ns.iter().copied())
        .map(Duration::from_nanos)
        .collect();
    let last = p.lines.last().cloned().unwrap_or_default();
    let mut m = BTreeMap::new();
    m.insert(
        "tick-median-ms".into(),
        ms(quantile(&ticks, 500).as_nanos() as f64),
    );
    m.insert(
        "tick-p99-ms".into(),
        ms(quantile(&ticks, 990).as_nanos() as f64),
    );
    let cpu = cpu_between(p.samples, p.window.from, p.window.to);
    m.insert(
        "cpu-ms-per-tick".into(),
        cpu / f64::from(p.window.ticks.max(1)),
    );
    m.insert("peak-rss-kib".into(), p.peak_rss as f64 / 1024.0);
    m.insert("mobs".into(), median_mobs(&lines) as f64);
    for (name, v) in [
        ("packets-in", last.packets_in),
        ("packets-out", last.packets_out),
        ("bytes-in", last.bytes_in),
        ("bytes-out", last.bytes_out),
        ("allocs", last.allocs),
        ("alloc-bytes", last.alloc_bytes),
    ] {
        m.insert(name.into(), v as f64);
    }
    m.insert(
        "join-latency-ms".into(),
        millis(quantile(&o.join_latency, 500)),
    );
    m.insert(
        "status-latency-ms".into(),
        millis(quantile(&o.status_latency, 500)),
    );
    RunResult {
        scenario: p.scenario.to_owned(),
        size: p.size,
        schedule_hash: o.schedule_hash,
        metrics: m,
        invalid: o.invalid().or_else(|| lost_work(p.log)),
        codec_failures: o
            .codec_failures
            .iter()
            .map(|c| format!("{}: {}", c.player, c.what))
            .collect(),
        players: o.players,
        reached_play: o.reached_play,
        refused: o.refused.values().sum(),
        disconnected: o.disconnected_count(),
        status_ok: o.status_ok,
        status_failed: o.status_failed.values().sum(),
        queue_full: p.log.matches("status queue is full").count(),
        median_slip_ms: millis(o.median_slip()),
        p99_slip_ms: millis(o.p99_slip()),
    }
}

#[cfg(test)]
mod tests;
