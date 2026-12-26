//! The metrics of an instance: OpenTelemetry instruments, which the endpoint
//! serves in the Prometheus text format and the `otlp` module pushes
//! ([ADR-0542](../../../../docs/adr/ADR-0542-metrics-are-opentelemetry-instruments.md)).
//! `--metrics-out` writes the same counters as JSON lines, for the benchmarks.

mod file;
mod http;
mod observe;
mod process;
mod prometheus;
mod provider;

pub use file::spawn;
pub(crate) use http::bind;
pub(crate) use provider::Metrics;

/// Allocations and allocated bytes so far; zero without the `metrics`
/// feature. The binary supplies it, because it owns the global allocator.
pub type AllocStats = fn() -> (u64, u64);

static ALLOC: std::sync::OnceLock<AllocStats> = std::sync::OnceLock::new();

/// Gives the endpoint the allocator's counts. The binary calls it before it
/// starts an instance.
pub fn set_alloc_stats(alloc: AllocStats) {
    // A second call keeps the first: there is one allocator.
    let _ = ALLOC.set(alloc);
}

pub(crate) fn alloc_stats() -> AllocStats {
    let none: AllocStats = || (0, 0);
    ALLOC.get().copied().unwrap_or(none)
}
