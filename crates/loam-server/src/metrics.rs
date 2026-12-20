//! `--metrics-out <file>`: one JSON line each second with the tick
//! durations since the last line, the counters and the tick number
//! ([ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)).
//!
//! `ponytail:` a file, not an endpoint. 0.7.0 adds the metrics endpoint,
//! and this flag then reads from it.

use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use loam_kernel::KernelStats;
use serde_json::json;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Allocations and allocated bytes so far; zero without the `metrics`
/// feature. The binary supplies it, because it owns the global allocator.
pub type AllocStats = fn() -> (u64, u64);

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
            let line = line(&stats, alloc, last);
            if writeln!(file, "{line}").is_err() || last {
                return;
            }
        }
    }))
}

fn line(stats: &KernelStats, alloc: AllocStats, last: bool) -> String {
    let net = loam_net::counters::snapshot();
    let (allocs, alloc_bytes) = alloc();
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    json!({
        "v": 1,
        "unix_ms": unix_ms,
        "tick": stats.ticks(),
        "tick_ns": stats.take_tick_ns(),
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
