//! `--metrics-out <file>`: one JSON line each second with the tick
//! durations since the last line, the counters and the tick number
//! ([ADR-0055](../../../../docs/adr/ADR-0055-metrics-feature-and-counting-allocator.md)).

use crate::clock::Clock;
use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use crate::kernel::KernelStats;
use serde_json::json;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::AllocStats;

/// Writes a line each second until `stop` is cancelled, then one last line
/// (marked `"final": true`) and returns.
///
/// # Errors
///
/// Fails if the file cannot be created.
pub fn spawn(
    path: &Path,
    stats: Arc<KernelStats>,
    alloc: AllocStats,
    clock: Arc<dyn Clock>,
    stop: CancellationToken,
) -> std::io::Result<JoinHandle<()>> {
    let mut file = std::fs::File::create(path)?;
    Ok(tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            let last = tokio::select! {
                _ = tick.tick() => false,
                () = stop.cancelled() => true,
            };
            let line = line(&stats, alloc, &*clock, last);
            if writeln!(file, "{line}").is_err() || last {
                return;
            }
        }
    }))
}

fn line(stats: &KernelStats, alloc: AllocStats, clock: &dyn Clock, last: bool) -> String {
    let net = crate::net::counters::snapshot();
    let (allocs, alloc_bytes) = alloc();
    let unix_ms = clock
        .wall()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    json!({
        "v": 1,
        "unix_ms": unix_ms,
        "tick": stats.ticks(),
        "tick_ns": stats.take_tick_ns(),
        "steps_ns": stats.steps().take(),
        "mobs": stats.gauges().mobs,
        "save_failures": stats.saves().failures(),
        "disk_usable_bytes": stats.saves().usable_space(),
        "packets_in": net.packets_in,
        "bytes_in": net.bytes_in,
        "packets_out": net.packets_out,
        "bytes_out": net.bytes_out,
        "allocs": allocs,
        "alloc_bytes": alloc_bytes,
        "final": last,
    })
    .to_string()
}
