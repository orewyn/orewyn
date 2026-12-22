//! The one source of the instance's metrics: the kernel's counters, the
//! network counters and the allocator. `--metrics-out` writes it as JSON lines
//! and the endpoint serves it in the Prometheus text format
//! ([ADR 0211](../../../../docs/adr/0211-one-metrics-source-and-a-prometheus-endpoint.md)).

mod file;
pub(crate) mod http;
mod prometheus;

pub use file::spawn;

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
