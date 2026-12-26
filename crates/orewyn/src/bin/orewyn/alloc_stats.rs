//! The allocation counts that the metrics report.

/// The counting allocator ([ADR-0055](../../docs/adr/ADR-0055-metrics-feature-and-counting-allocator.md)).
#[cfg(feature = "metrics")]
#[global_allocator]
static ALLOC: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

/// Allocations and allocated bytes so far.
#[cfg(feature = "metrics")]
pub(crate) fn alloc_stats() -> (u64, u64) {
    let s = ALLOC.stats();
    (s.allocations as u64, s.bytes_allocated as u64)
}

#[cfg(not(feature = "metrics"))]
pub(crate) const fn alloc_stats() -> (u64, u64) {
    (0, 0)
}
